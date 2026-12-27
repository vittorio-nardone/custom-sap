/*
 * Otto Link session for OttoTerminal (Path U Fase 2).
 * Wire: HELLO / PING / EXIT / ERROR, DISP off-screen FB, INPUT keys, NET STATUS/HTTP.
 * Canvas scanout (VGA4) is a follow-up; FB lives in SPIRAM for clients.
 */
#pragma once

#include "otto_link.h"

#include <stddef.h>
#include <stdint.h>

class OttoLinkSession {
public:
  using TxFn = void (*)(uint8_t const * data, size_t len, void * ctx);

  void begin(TxFn tx, void * ctx);
  void end();

  bool active() const { return m_active; }
  bool gfxMode() const { return m_gfxMode; }

  /** Enter Link: reset parser, send HELLO. */
  void enter();
  /** Leave Link (after EXIT or local abort). */
  void leave();

  /**
   * While VT100: feed every Otto RX byte. Returns true if enter CSI completed
   * (caller should not also paint that CSI to the Terminal).
   */
  bool feedVt100(uint8_t c);

  /** While Link: feed Otto RX byte; handles frames. */
  void feedLink(uint8_t c);

  /** Send INPUT.KEY (FabGL virtual key). */
  void sendKey(uint8_t vkey, bool down);
  /** Send INPUT.KEY_ASCII (printable / ESC as 0x1B). */
  void sendKeyAscii(uint8_t ascii, bool down);

  /** Deferred NET.HTTP_REQ work (call from loop). */
  void poll();

  uint8_t const * fb() const { return m_fb; }
  /** True if DISP mutated FB since last take; clears the flag. */
  bool takeFbDirty();
  uint32_t httpBytes() const { return m_httpBytes; }
  uint32_t httpMs() const { return m_httpMs; }

private:
  void txFrame(uint8_t ch, uint8_t cmd, uint8_t const * payload, uint8_t len);
  void handleFrame(OttoLink::Frame const & fr);
  void handleLink(OttoLink::Frame const & fr);
  void handleDisp(OttoLink::Frame const & fr);
  void handleNet(OttoLink::Frame const & fr);
  bool ensureFb();
  void fbClear(uint8_t color);
  void fbXorSprite(uint8_t x, uint8_t y, uint8_t n, uint8_t const * rows);
  void fbBlit(uint8_t x, uint8_t y, uint8_t w, uint8_t h, uint8_t const * pixels);
  void fbBlitChip8Row4x(uint8_t chip8Y, uint8_t const * pixels16);
  void runHttp(uint8_t const * url, uint8_t urlLen);

  TxFn    m_tx = nullptr;
  void *  m_ctx = nullptr;
  bool    m_active = false;
  bool    m_gfxMode = false;
  bool    m_fbDirty = false;
  bool    m_httpPending = false;
  uint8_t m_httpUrl[200]{};
  uint8_t m_httpUrlLen = 0;
  uint8_t m_seq = 1;
  uint8_t * m_fb = nullptr;
  uint32_t m_httpBytes = 0;
  uint32_t m_httpMs = 0;
  uint32_t m_helloBurstUntil = 0;
  uint32_t m_helloLastMs = 0;

  OttoLink::FrameParser m_rx;
  OttoLink::EnterCsi    m_enter;
};
