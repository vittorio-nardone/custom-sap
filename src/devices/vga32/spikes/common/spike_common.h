/*
 * Shared helpers for Otto Link Fase-0 spikes (VGA32).
 * Header-only so each Arduino sketch can #include it via --library.
 */
#pragma once

#include <Arduino.h>
#include <esp_heap_caps.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>

// --- Target canvas under test (H1) ------------------------------------------
#ifndef SPIKE_FB_W
#define SPIKE_FB_W 256
#endif
#ifndef SPIKE_FB_H
#define SPIKE_FB_H 192
#endif
#ifndef SPIKE_FB_BPP
#define SPIKE_FB_BPP 2 /* 4 colours */
#endif

#define SPIKE_FB_BYTES ((SPIKE_FB_W * SPIKE_FB_H * SPIKE_FB_BPP) / 8)

// Otto ACIA #1 bridge pins on TTGO VGA32 (same as OttoTerminal)
#ifndef SPIKE_OTTO_UART_NUM
#define SPIKE_OTTO_UART_NUM 2
#endif
#ifndef SPIKE_OTTO_UART_TX
#define SPIKE_OTTO_UART_TX 2
#endif
#ifndef SPIKE_OTTO_UART_RX
#define SPIKE_OTTO_UART_RX 34
#endif

// Otto Link framing (draft — see docs/otto-link-plan.md)
static constexpr uint8_t SPIKE_SOF0 = 0xA5;
static constexpr uint8_t SPIKE_SOF1 = 0x5A;
static constexpr uint8_t SPIKE_CH_LINK = 0x00;
static constexpr uint8_t SPIKE_CH_DISP = 0x01;
static constexpr uint8_t SPIKE_CH_INPUT = 0x02;
static constexpr uint8_t SPIKE_CH_NET = 0x03;

static constexpr uint8_t SPIKE_LINK_HELLO = 0x01;
static constexpr uint8_t SPIKE_LINK_EXIT = 0x02;
static constexpr uint8_t SPIKE_LINK_PING = 0x03;
static constexpr uint8_t SPIKE_LINK_PONG = 0x04;
static constexpr uint8_t SPIKE_LINK_ERROR = 0x05;

static constexpr uint8_t SPIKE_NET_STATUS = 0x01;
static constexpr uint8_t SPIKE_NET_HTTP_REQ = 0x02;
static constexpr uint8_t SPIKE_NET_HTTP_RESP = 0x03;

// CSI ?7700h enter sequence (bytes after ESC)
// ESC [ ? 7 7 0 0 h
inline bool spikeIsEnterLinkByte(uint8_t /*st*/, uint8_t /*c*/) { return false; }

struct SpikeHeapSnap {
  uint32_t internal_free;
  uint32_t internal_largest;
  uint32_t dma_free;
  uint32_t dma_largest;
  uint32_t spiram_free;
};

inline void spikeHeapSnap(SpikeHeapSnap * out)
{
  out->internal_free = heap_caps_get_free_size(MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
  out->internal_largest = heap_caps_get_largest_free_block(MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
  out->dma_free = heap_caps_get_free_size(MALLOC_CAP_DMA);
  out->dma_largest = heap_caps_get_largest_free_block(MALLOC_CAP_DMA);
  out->spiram_free = heap_caps_get_free_size(MALLOC_CAP_SPIRAM);
}

inline void spikeLog(const char * fmt, ...)
{
  char buf[256];
  va_list ap;
  va_start(ap, fmt);
  vsnprintf(buf, sizeof(buf), fmt, ap);
  va_end(ap);
  Serial.print(buf);
}

inline void spikeLogHeap(const char * tag)
{
  SpikeHeapSnap s{};
  spikeHeapSnap(&s);
  spikeLog("[%s] INTERNAL free=%u KB largest=%u KB | DMA free=%u KB largest=%u KB | SPIRAM free=%u KB\r\n",
           tag,
           (unsigned)(s.internal_free / 1024),
           (unsigned)(s.internal_largest / 1024),
           (unsigned)(s.dma_free / 1024),
           (unsigned)(s.dma_largest / 1024),
           (unsigned)(s.spiram_free / 1024));
}

inline void * spikeAllocFb(const char ** where)
{
  void * p = heap_caps_malloc(SPIKE_FB_BYTES, MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT);
  if (p) {
    *where = "SPIRAM";
    memset(p, 0, SPIKE_FB_BYTES);
    return p;
  }
  p = heap_caps_malloc(SPIKE_FB_BYTES, MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
  if (p) {
    *where = "INTERNAL";
    memset(p, 0, SPIKE_FB_BYTES);
    return p;
  }
  *where = "FAIL";
  return nullptr;
}

inline uint8_t spikeXor(const uint8_t * data, size_t n)
{
  uint8_t x = 0;
  for (size_t i = 0; i < n; ++i)
    x ^= data[i];
  return x;
}

/** Build one Otto Link frame into out[]. Returns total bytes or 0 on error. */
inline size_t spikeBuildFrame(uint8_t * out, size_t outCap,
                              uint8_t verFlags, uint8_t ch, uint8_t cmd, uint8_t seq,
                              const uint8_t * payload, uint8_t len)
{
  size_t need = 2 + 5 + (size_t)len + 1;
  if (outCap < need || len > 250)
    return 0;
  out[0] = SPIKE_SOF0;
  out[1] = SPIKE_SOF1;
  out[2] = verFlags;
  out[3] = ch;
  out[4] = cmd;
  out[5] = seq;
  out[6] = len;
  if (len && payload)
    memcpy(out + 7, payload, len);
  out[7 + len] = spikeXor(out + 2, 5 + (size_t)len);
  return need;
}

enum class SpikeLinkParse : uint8_t {
  Hunt0,
  Hunt1,
  Hdr,   // collecting ver..len (5 bytes)
  Pay,   // payload + xor
};

struct SpikeLinkRx {
  SpikeLinkParse st = SpikeLinkParse::Hunt0;
  uint8_t hdr[5];
  uint8_t hdr_i = 0;
  uint8_t payload[250];
  uint8_t len = 0;
  uint8_t got = 0;
  uint8_t verFlags = 0, ch = 0, cmd = 0, seq = 0;
  bool frame_ready = false;
};

inline void spikeLinkRxReset(SpikeLinkRx * rx)
{
  rx->st = SpikeLinkParse::Hunt0;
  rx->hdr_i = 0;
  rx->len = 0;
  rx->got = 0;
  rx->frame_ready = false;
}

/** Feed one byte. Returns true when a full valid frame is in rx. */
inline bool spikeLinkRxByte(SpikeLinkRx * rx, uint8_t c)
{
  switch (rx->st) {
    case SpikeLinkParse::Hunt0:
      if (c == SPIKE_SOF0)
        rx->st = SpikeLinkParse::Hunt1;
      break;
    case SpikeLinkParse::Hunt1:
      if (c == SPIKE_SOF1) {
        rx->st = SpikeLinkParse::Hdr;
        rx->hdr_i = 0;
      } else if (c == SPIKE_SOF0) {
        rx->st = SpikeLinkParse::Hunt1;
      } else {
        rx->st = SpikeLinkParse::Hunt0;
      }
      break;
    case SpikeLinkParse::Hdr:
      rx->hdr[rx->hdr_i++] = c;
      if (rx->hdr_i >= 5) {
        rx->verFlags = rx->hdr[0];
        rx->ch = rx->hdr[1];
        rx->cmd = rx->hdr[2];
        rx->seq = rx->hdr[3];
        rx->len = rx->hdr[4];
        rx->got = 0;
        rx->st = SpikeLinkParse::Pay;
      }
      break;
    case SpikeLinkParse::Pay: {
      if (rx->got < rx->len) {
        rx->payload[rx->got++] = c;
        break;
      }
      // c is XOR
      uint8_t tmp[5 + 250];
      memcpy(tmp, rx->hdr, 5);
      if (rx->len)
        memcpy(tmp + 5, rx->payload, rx->len);
      uint8_t expect = spikeXor(tmp, 5 + (size_t)rx->len);
      spikeLinkRxReset(rx);
      if (c == expect) {
        // restore fields for caller
        rx->verFlags = tmp[0];
        rx->ch = tmp[1];
        rx->cmd = tmp[2];
        rx->seq = tmp[3];
        rx->len = tmp[4];
        if (rx->len)
          memcpy(rx->payload, tmp + 5, rx->len);
        rx->frame_ready = true;
        return true;
      }
      break;
    }
  }
  return false;
}

/** Tiny CSI detector for ESC [ ? 7700 h */
struct SpikeEnterCsi {
  uint8_t st = 0; // 0 norm, 1 esc, 2 csi, 3 qmark, then digit match
  uint8_t di = 0;
  static constexpr char const * kDigits = "7700";

  void reset() { st = 0; di = 0; }

  bool feed(uint8_t c)
  {
    switch (st) {
      case 0:
        if (c == 0x1B) { st = 1; }
        break;
      case 1:
        if (c == '[') { st = 2; }
        else if (c != 0x1B) { reset(); }
        break;
      case 2:
        if (c == '?') { st = 3; di = 0; }
        else { reset(); }
        break;
      case 3:
        if (c == (uint8_t)kDigits[di]) {
          di++;
          if (di == 4)
            st = 4;
        } else {
          reset();
        }
        break;
      case 4:
        if (c == 'h' || c == 'H') {
          reset();
          return true;
        }
        reset();
        break;
      default:
        reset();
        break;
    }
    return false;
  }
};

inline bool spikeGoNoGoHeap(const SpikeHeapSnap * s, uint32_t minInternalKb, uint32_t minLargestKb)
{
  return (s->internal_free / 1024) >= minInternalKb &&
         (s->internal_largest / 1024) >= minLargestKb;
}
