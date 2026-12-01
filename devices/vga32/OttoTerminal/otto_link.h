/*
 * Otto Link v0 — framing + CSI enter detector (Path U).
 * Spec: docs/otto-link-protocol.md
 */
#pragma once

#include <stddef.h>
#include <stdint.h>

namespace OttoLink {

static constexpr uint8_t SOF0 = 0xA5;
static constexpr uint8_t SOF1 = 0x5A;
static constexpr uint8_t VER_FLAGS = 0x10;

static constexpr uint8_t CH_LINK  = 0x00;
static constexpr uint8_t CH_DISP  = 0x01;
static constexpr uint8_t CH_INPUT = 0x02;
static constexpr uint8_t CH_NET   = 0x03;

static constexpr uint8_t LINK_HELLO = 0x01;
static constexpr uint8_t LINK_EXIT  = 0x02;
static constexpr uint8_t LINK_PING  = 0x03;
static constexpr uint8_t LINK_PONG  = 0x04;
static constexpr uint8_t LINK_ERROR = 0x05;

static constexpr uint8_t DISP_MODE       = 0x01;
static constexpr uint8_t DISP_CLEAR      = 0x02;
static constexpr uint8_t DISP_FB         = 0x03;
static constexpr uint8_t DISP_XOR_SPRITE = 0x04;

static constexpr uint8_t INPUT_KEY       = 0x01;
static constexpr uint8_t INPUT_KEY_ASCII = 0x02;

static constexpr uint8_t NET_STATUS    = 0x01;
static constexpr uint8_t NET_HTTP_REQ  = 0x02;
static constexpr uint8_t NET_HTTP_RESP = 0x03;

static constexpr uint8_t ERR_BAD_XOR     = 0x01;
static constexpr uint8_t ERR_UNKNOWN_CMD = 0x02;
static constexpr uint8_t ERR_BAD_LEN     = 0x03;
static constexpr uint8_t ERR_BUSY        = 0x04;
static constexpr uint8_t ERR_BAD_VER     = 0x05;

static constexpr uint8_t CAP_DISP       = 0x01;
static constexpr uint8_t CAP_INPUT      = 0x02;
static constexpr uint8_t CAP_NET        = 0x04;
static constexpr uint8_t CAP_XOR_SPRITE = 0x08;

static constexpr int FB_W = 256;
static constexpr int FB_H = 192;
static constexpr int FB_BYTES = (FB_W * FB_H * 2) / 8;  // 2 bpp

uint8_t xor8(uint8_t const * data, size_t n);

/** Build frame into out[]; returns length or 0. */
size_t buildFrame(uint8_t * out, size_t outCap,
                  uint8_t ch, uint8_t cmd, uint8_t seq,
                  uint8_t const * payload, uint8_t len,
                  uint8_t verFlags = VER_FLAGS);

struct Frame {
  uint8_t verFlags = 0;
  uint8_t ch = 0;
  uint8_t cmd = 0;
  uint8_t seq = 0;
  uint8_t len = 0;
  uint8_t payload[250]{};
};

class FrameParser {
public:
  void reset();
  /** Feed one byte; returns true when a valid frame is in last(). */
  bool feed(uint8_t c);
  Frame const & last() const { return m_last; }

private:
  enum class St : uint8_t { Hunt0, Hunt1, Hdr, Pay };
  St      m_st = St::Hunt0;
  uint8_t m_hdr[5]{};
  uint8_t m_hdrI = 0;
  uint8_t m_got = 0;
  Frame   m_last{};
};

/** Detect ESC [ ? 7700 h */
class EnterCsi {
public:
  void reset();
  bool feed(uint8_t c);

private:
  uint8_t m_st = 0;
  uint8_t m_di = 0;
};

}  // namespace OttoLink
