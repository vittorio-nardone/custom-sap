#include "otto_link_session.h"

#include "otto_config.h"

#include <WiFi.h>
#include <WiFiClientSecure.h>
#include <esp_heap_caps.h>
#include <string.h>

void OttoLinkSession::begin(TxFn tx, void * ctx)
{
  m_tx = tx;
  m_ctx = ctx;
  m_active = false;
  m_gfxMode = false;
  m_fbDirty = false;
  m_httpPending = false;
  m_seq = 1;
  m_rx.reset();
  m_enter.reset();
  ensureFb();
}

bool OttoLinkSession::takeFbDirty()
{
  bool d = m_fbDirty;
  m_fbDirty = false;
  return d;
}

void OttoLinkSession::end()
{
  leave();
  if (m_fb) {
    heap_caps_free(m_fb);
    m_fb = nullptr;
  }
}

bool OttoLinkSession::ensureFb()
{
  if (m_fb)
    return true;
  m_fb = (uint8_t *)heap_caps_malloc(OttoLink::FB_BYTES,
                                     MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT);
  if (!m_fb)
    m_fb = (uint8_t *)heap_caps_malloc(OttoLink::FB_BYTES,
                                       MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
  if (m_fb)
    memset(m_fb, 0, OttoLink::FB_BYTES);
  return m_fb != nullptr;
}

void OttoLinkSession::txFrame(uint8_t ch, uint8_t cmd,
                              uint8_t const * payload, uint8_t len)
{
  if (!m_tx)
    return;
  uint8_t buf[8 + 250];
  size_t n = OttoLink::buildFrame(buf, sizeof(buf), ch, cmd, m_seq++, payload, len);
  if (n)
    m_tx(buf, n, m_ctx);
}

void OttoLinkSession::enter()
{
  m_active = true;
  m_gfxMode = false;
  m_fbDirty = false;
  m_httpPending = false;
  m_rx.reset();
  m_enter.reset();
  ensureFb();

  uint8_t caps[4] = {
      (uint8_t)(OttoLink::CAP_DISP | OttoLink::CAP_INPUT | OttoLink::CAP_NET |
                OttoLink::CAP_XOR_SPRITE),
      0x00,
      (uint8_t)(OttoLink::FB_W / 8),
      (uint8_t)(OttoLink::FB_H / 8),
  };
  txFrame(OttoLink::CH_LINK, OttoLink::LINK_HELLO, caps, sizeof(caps));
  // Retransmit HELLO for ~1.2 s — Otto may still be finishing CSI TX / IRQ settle.
  m_helloBurstUntil = millis() + 1200;
  m_helloLastMs = millis();
#if OTTO_USB_MIRROR
  Serial.printf("\r\n[OttoLink] ENTER — HELLO burst\r\n");
#endif
}

void OttoLinkSession::leave()
{
  m_active = false;
  m_gfxMode = false;
  m_fbDirty = false;
  m_httpPending = false;
  m_helloBurstUntil = 0;
  m_rx.reset();
  m_enter.reset();
#if OTTO_USB_MIRROR
  Serial.printf("\r\n[OttoLink] LEAVE\r\n");
#endif
}

bool OttoLinkSession::feedVt100(uint8_t c)
{
  if (m_active)
    return false;
  return m_enter.feed(c);
}

void OttoLinkSession::feedLink(uint8_t c)
{
  if (!m_active)
    return;
  if (m_rx.feed(c))
    handleFrame(m_rx.last());
}

void OttoLinkSession::sendKey(uint8_t vkey, bool down)
{
  if (!m_active)
    return;
  uint8_t pl[2] = { vkey, down ? (uint8_t)1 : (uint8_t)0 };
  txFrame(OttoLink::CH_INPUT, OttoLink::INPUT_KEY, pl, 2);
}

void OttoLinkSession::sendKeyAscii(uint8_t ascii, bool down)
{
  if (!m_active || ascii == 0)
    return;
  uint8_t pl[2] = { ascii, down ? (uint8_t)1 : (uint8_t)0 };
  txFrame(OttoLink::CH_INPUT, OttoLink::INPUT_KEY_ASCII, pl, 2);
}

void OttoLinkSession::poll()
{
  if (!m_active)
    return;

  if (m_helloBurstUntil != 0) {
    uint32_t const now = millis();
    if (now >= m_helloBurstUntil) {
      m_helloBurstUntil = 0;
    } else if (now - m_helloLastMs >= 40) {
      m_helloLastMs = now;
      uint8_t caps[4] = {
          (uint8_t)(OttoLink::CAP_DISP | OttoLink::CAP_INPUT | OttoLink::CAP_NET |
                    OttoLink::CAP_XOR_SPRITE),
          0x00,
          (uint8_t)(OttoLink::FB_W / 8),
          (uint8_t)(OttoLink::FB_H / 8),
      };
      txFrame(OttoLink::CH_LINK, OttoLink::LINK_HELLO, caps, sizeof(caps));
    }
  }

  if (!m_httpPending)
    return;
  m_httpPending = false;
  runHttp(m_httpUrl, m_httpUrlLen);
  uint8_t resp[6];
  resp[0] = (uint8_t)(m_httpBytes & 0xFF);
  resp[1] = (uint8_t)((m_httpBytes >> 8) & 0xFF);
  resp[2] = (uint8_t)((m_httpBytes >> 16) & 0xFF);
  resp[3] = (uint8_t)((m_httpBytes >> 24) & 0xFF);
  resp[4] = (uint8_t)(m_httpMs & 0xFF);
  resp[5] = (uint8_t)((m_httpMs >> 8) & 0xFF);
  txFrame(OttoLink::CH_NET, OttoLink::NET_HTTP_RESP, resp, 6);
}

void OttoLinkSession::handleFrame(OttoLink::Frame const & fr)
{
  if (((fr.verFlags >> 4) & 0x0F) != 0x01) {
    uint8_t code = OttoLink::ERR_BAD_VER;
    txFrame(OttoLink::CH_LINK, OttoLink::LINK_ERROR, &code, 1);
    return;
  }
  switch (fr.ch) {
    case OttoLink::CH_LINK:
      handleLink(fr);
      break;
    case OttoLink::CH_DISP:
      handleDisp(fr);
      break;
    case OttoLink::CH_NET:
      handleNet(fr);
      break;
    case OttoLink::CH_INPUT:
      // Otto → VGA32 INPUT not used in v0
      break;
    default: {
      uint8_t code = OttoLink::ERR_UNKNOWN_CMD;
      txFrame(OttoLink::CH_LINK, OttoLink::LINK_ERROR, &code, 1);
      break;
    }
  }
}

void OttoLinkSession::handleLink(OttoLink::Frame const & fr)
{
  switch (fr.cmd) {
    case OttoLink::LINK_PING:
      txFrame(OttoLink::CH_LINK, OttoLink::LINK_PONG, fr.payload, fr.len);
      break;
    case OttoLink::LINK_EXIT:
      leave();
      break;
    case OttoLink::LINK_HELLO:
    case OttoLink::LINK_PONG:
    case OttoLink::LINK_ERROR:
      break;
    default: {
      uint8_t code = OttoLink::ERR_UNKNOWN_CMD;
      txFrame(OttoLink::CH_LINK, OttoLink::LINK_ERROR, &code, 1);
      break;
    }
  }
}

void OttoLinkSession::fbClear(uint8_t color)
{
  if (!ensureFb())
    return;
  uint8_t c = color & 0x03;
  uint8_t b = (uint8_t)((c << 6) | (c << 4) | (c << 2) | c);
  memset(m_fb, b, OttoLink::FB_BYTES);
}

static inline void fbSetPixel(uint8_t * fb, int x, int y, uint8_t color)
{
  if (x < 0 || y < 0 || x >= OttoLink::FB_W || y >= OttoLink::FB_H)
    return;
  size_t bitIndex = (size_t)y * OttoLink::FB_W + (size_t)x;
  size_t byteIndex = bitIndex / 4;
  int shift = 6 - (int)((bitIndex % 4) * 2);
  uint8_t mask = (uint8_t)(0x03 << shift);
  fb[byteIndex] = (uint8_t)((fb[byteIndex] & ~mask) | ((color & 0x03) << shift));
}

static inline uint8_t fbGetPixel(uint8_t const * fb, int x, int y)
{
  if (x < 0 || y < 0 || x >= OttoLink::FB_W || y >= OttoLink::FB_H)
    return 0;
  size_t bitIndex = (size_t)y * OttoLink::FB_W + (size_t)x;
  size_t byteIndex = bitIndex / 4;
  int shift = 6 - (int)((bitIndex % 4) * 2);
  return (uint8_t)((fb[byteIndex] >> shift) & 0x03);
}

void OttoLinkSession::fbXorSprite(uint8_t x, uint8_t y, uint8_t n, uint8_t const * rows)
{
  if (!ensureFb() || !rows)
    return;
  for (uint8_t row = 0; row < n; ++row) {
    uint8_t bits = rows[row];
    for (int col = 0; col < 8; ++col) {
      if (bits & (0x80 >> col)) {
        int px = (int)x + col;
        int py = (int)y + (int)row;
        if (px < 0 || py < 0 || px >= OttoLink::FB_W || py >= OttoLink::FB_H)
          continue;  // clip
        uint8_t cur = fbGetPixel(m_fb, px, py);
        fbSetPixel(m_fb, px, py, cur ^ 0x03);  // XOR vs white-ish index
      }
    }
  }
}

void OttoLinkSession::fbBlit(uint8_t x, uint8_t y, uint8_t w, uint8_t h,
                             uint8_t const * pixels)
{
  if (!ensureFb() || !pixels || (w % 4) != 0)
    return;
  if ((int)x + (int)w > OttoLink::FB_W || (int)y + (int)h > OttoLink::FB_H)
    return;
  size_t need = ((size_t)w * (size_t)h) / 4;
  (void)need;
  size_t pi = 0;
  for (uint8_t row = 0; row < h; ++row) {
    for (uint8_t col = 0; col < w; col += 4) {
      uint8_t packed = pixels[pi++];
      for (int k = 0; k < 4; ++k) {
        uint8_t color = (uint8_t)((packed >> (6 - 2 * k)) & 0x03);
        fbSetPixel(m_fb, x + col + k, y + row, color);
      }
    }
  }
}

/** CHIP-8 64×1 scanline → 4× block pixels, centered in 256×192 (y0=32). */
void OttoLinkSession::fbBlitChip8Row4x(uint8_t chip8Y, uint8_t const * pixels16)
{
  if (!ensureFb() || !pixels16 || chip8Y >= 32)
    return;
  int const y0 = 32 + (int)chip8Y * 4;
  for (int cx = 0; cx < 64; ++cx) {
    uint8_t packed = pixels16[cx >> 2];
    uint8_t color = (uint8_t)((packed >> (6 - 2 * (cx & 3))) & 0x03);
    int const x0 = cx * 4;
    for (int dy = 0; dy < 4; ++dy) {
      for (int dx = 0; dx < 4; ++dx)
        fbSetPixel(m_fb, x0 + dx, y0 + dy, color);
    }
  }
}

void OttoLinkSession::handleDisp(OttoLink::Frame const & fr)
{
  switch (fr.cmd) {
    case OttoLink::DISP_MODE:
      if (fr.len >= 1) {
        m_gfxMode = (fr.payload[0] == 1);
        if (m_gfxMode)
          m_fbDirty = true;
      }
      break;
    case OttoLink::DISP_CLEAR:
      fbClear(fr.len >= 1 ? fr.payload[0] : 0);
      m_fbDirty = true;
      break;
    case OttoLink::DISP_FB:
      if (fr.len >= 4) {
        uint8_t const x = fr.payload[0];
        uint8_t const y = fr.payload[1];
        uint8_t const w = fr.payload[2];
        uint8_t const h = fr.payload[3];
        // CHIP-8 rows are 64×1 (16 pixel bytes). Scale here so Otto stays light on the wire.
        if (x == 0 && w == 64 && h == 1 && fr.len >= 20 && y < 32) {
          fbBlitChip8Row4x(y, fr.payload + 4);
        } else {
          fbBlit(x, y, w, h, fr.payload + 4);
        }
        m_fbDirty = true;
      }
      break;
    case OttoLink::DISP_XOR_SPRITE:
      if (fr.len >= 3) {
        fbXorSprite(fr.payload[0], fr.payload[1], fr.payload[2], fr.payload + 3);
        m_fbDirty = true;
      }
      break;
    default: {
      uint8_t code = OttoLink::ERR_UNKNOWN_CMD;
      txFrame(OttoLink::CH_LINK, OttoLink::LINK_ERROR, &code, 1);
      break;
    }
  }
}

void OttoLinkSession::handleNet(OttoLink::Frame const & fr)
{
  switch (fr.cmd) {
    case OttoLink::NET_STATUS: {
      bool up = (WiFi.status() == WL_CONNECTED);
      uint8_t st[3] = { up ? (uint8_t)1 : (uint8_t)0,
                        (uint8_t)(WiFi.RSSI() & 0xFF), 0 };
      txFrame(OttoLink::CH_NET, OttoLink::NET_STATUS, st, 3);
      break;
    }
    case OttoLink::NET_HTTP_REQ: {
      m_httpUrlLen = 0;
      if (fr.len >= 1) {
        // flags:u8 + url
        uint8_t urlLen = (uint8_t)(fr.len - 1);
        if (urlLen > sizeof(m_httpUrl))
          urlLen = sizeof(m_httpUrl);
        memcpy(m_httpUrl, fr.payload + 1, urlLen);
        m_httpUrlLen = urlLen;
      }
      m_httpPending = true;
      break;
    }
    default: {
      uint8_t code = OttoLink::ERR_UNKNOWN_CMD;
      txFrame(OttoLink::CH_LINK, OttoLink::LINK_ERROR, &code, 1);
      break;
    }
  }
}

void OttoLinkSession::runHttp(uint8_t const * url, uint8_t urlLen)
{
  m_httpBytes = 0;
  m_httpMs = 0;
  if (WiFi.status() != WL_CONNECTED)
    return;

  char urlBuf[256];
  if (urlLen == 0) {
    strncpy(urlBuf, OTTO_WIFI_CATALOG_INDEX_URL, sizeof(urlBuf) - 1);
    urlBuf[sizeof(urlBuf) - 1] = '\0';
  } else {
    if (urlLen >= sizeof(urlBuf))
      urlLen = sizeof(urlBuf) - 1;
    memcpy(urlBuf, url, urlLen);
    urlBuf[urlLen] = '\0';
  }

  if (strncmp(urlBuf, "https://", 8) != 0)
    return;
  char * rest = urlBuf + 8;
  char * slash = strchr(rest, '/');
  char host[128];
  char path[160];
  if (!slash) {
    strncpy(host, rest, sizeof(host) - 1);
    host[sizeof(host) - 1] = '\0';
    strcpy(path, "/");
  } else {
    size_t hostLen = (size_t)(slash - rest);
    if (hostLen >= sizeof(host))
      hostLen = sizeof(host) - 1;
    memcpy(host, rest, hostLen);
    host[hostLen] = '\0';
    strncpy(path, slash, sizeof(path) - 1);
    path[sizeof(path) - 1] = '\0';
  }

  WiFiClientSecure client;
  client.setInsecure();
  uint32_t t0 = millis();
  if (!client.connect(host, 443))
    return;
  client.printf("GET %s HTTP/1.0\r\nHost: %s\r\nConnection: close\r\n\r\n", path, host);
  while (client.connected() || client.available()) {
    while (client.available()) {
      client.read();
      m_httpBytes++;
      if (m_httpBytes > 65536)
        break;
    }
    if (m_httpBytes > 65536)
      break;
    delay(1);
  }
  client.stop();
  m_httpMs = millis() - t0;
}
