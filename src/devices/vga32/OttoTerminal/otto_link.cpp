#include "otto_link.h"

#include <string.h>

namespace OttoLink {

uint8_t xor8(uint8_t const * data, size_t n)
{
  uint8_t x = 0;
  for (size_t i = 0; i < n; ++i)
    x ^= data[i];
  return x;
}

size_t buildFrame(uint8_t * out, size_t outCap,
                  uint8_t ch, uint8_t cmd, uint8_t seq,
                  uint8_t const * payload, uint8_t len,
                  uint8_t verFlags)
{
  size_t need = 2 + 5 + (size_t)len + 1;
  if (!out || outCap < need || len > 250)
    return 0;
  out[0] = SOF0;
  out[1] = SOF1;
  out[2] = verFlags;
  out[3] = ch;
  out[4] = cmd;
  out[5] = seq;
  out[6] = len;
  if (len && payload)
    memcpy(out + 7, payload, len);
  out[7 + len] = xor8(out + 2, 5 + (size_t)len);
  return need;
}

void FrameParser::reset()
{
  m_st = St::Hunt0;
  m_hdrI = 0;
  m_got = 0;
}

bool FrameParser::feed(uint8_t c)
{
  switch (m_st) {
    case St::Hunt0:
      if (c == SOF0)
        m_st = St::Hunt1;
      break;
    case St::Hunt1:
      if (c == SOF1) {
        m_st = St::Hdr;
        m_hdrI = 0;
      } else if (c != SOF0) {
        m_st = St::Hunt0;
      }
      break;
    case St::Hdr:
      m_hdr[m_hdrI++] = c;
      if (m_hdrI >= 5) {
        m_last.verFlags = m_hdr[0];
        m_last.ch = m_hdr[1];
        m_last.cmd = m_hdr[2];
        m_last.seq = m_hdr[3];
        m_last.len = m_hdr[4];
        m_got = 0;
        if (m_last.len > 250) {
          reset();
          break;
        }
        m_st = St::Pay;
      }
      break;
    case St::Pay:
      if (m_got < m_last.len) {
        m_last.payload[m_got++] = c;
        break;
      }
      {
        uint8_t body[5 + 250];
        memcpy(body, m_hdr, 5);
        if (m_last.len)
          memcpy(body + 5, m_last.payload, m_last.len);
        uint8_t expect = xor8(body, 5 + (size_t)m_last.len);
        reset();
        if (c == expect) {
          m_last.verFlags = body[0];
          m_last.ch = body[1];
          m_last.cmd = body[2];
          m_last.seq = body[3];
          m_last.len = body[4];
          if (m_last.len)
            memcpy(m_last.payload, body + 5, m_last.len);
          return true;
        }
      }
      break;
  }
  return false;
}

void EnterCsi::reset()
{
  m_st = 0;
  m_di = 0;
}

bool EnterCsi::feed(uint8_t c)
{
  static char const kDigits[] = "7700";
  switch (m_st) {
    case 0:
      if (c == 0x1B)
        m_st = 1;
      break;
    case 1:
      if (c == '[')
        m_st = 2;
      else if (c != 0x1B)
        reset();
      break;
    case 2:
      if (c == '?') {
        m_st = 3;
        m_di = 0;
      } else {
        reset();
      }
      break;
    case 3:
      if (c == (uint8_t)kDigits[m_di]) {
        m_di++;
        if (m_di == 4)
          m_st = 4;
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

}  // namespace OttoLink
