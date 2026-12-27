/*
 * Spike D — H4 VT100 <-> Otto Link framing
 *
 * USB Serial @ 115200:
 *   - Status / metrics
 *   - Can act as "Otto" for lab tests without the CPU board
 * UART2 (GPIO34 RX / GPIO2 TX): real Otto ACIA #1 (level shifter)
 *
 * Default VT100: bridge USB <-> OttoUART (like a dumb cable + monitor).
 * Enter Link: ESC [ ? 7700 h from either side, or USB '!' shortcut.
 * Link mode: frames on OttoUART and USB; PING->PONG; EXIT->VT100.
 *
 * Host: python scripts/python/otto_link_spike_host.py --port ...
 * Flash: ./src/devices/vga32/spikes/build-spike.sh spike_d_link upload
 */
#include <HardwareSerial.h>
#include "spike_common.h"

HardwareSerial OttoSerial(SPIKE_OTTO_UART_NUM);

enum class Mode : uint8_t { Vt100, Link };
static Mode s_mode = Mode::Vt100;
static SpikeEnterCsi s_enterUsb;
static SpikeEnterCsi s_enterOtto;
static SpikeLinkRx s_rx;
static uint8_t s_seq = 1;
static uint32_t s_framesOk = 0;
static uint32_t s_pongCount = 0;

static void sendFrameTo(Stream & out, uint8_t ch, uint8_t cmd,
                        const uint8_t * payload, uint8_t len)
{
  uint8_t buf[8 + 250];
  size_t n = spikeBuildFrame(buf, sizeof(buf), 0x10, ch, cmd, s_seq++, payload, len);
  if (!n)
    return;
  out.write(buf, n);
}

static void sendFrameBoth(uint8_t ch, uint8_t cmd, const uint8_t * payload, uint8_t len)
{
  sendFrameTo(OttoSerial, ch, cmd, payload, len);
  sendFrameTo(Serial, ch, cmd, payload, len);
}

static void enterLink()
{
  s_mode = Mode::Link;
  spikeLinkRxReset(&s_rx);
  s_enterUsb.reset();
  s_enterOtto.reset();
  spikeLog("MODE -> LINK\r\n");
  uint8_t caps[4] = { 0x01, 0x00, 0x00, 0x01 };
  sendFrameBoth(SPIKE_CH_LINK, SPIKE_LINK_HELLO, caps, sizeof(caps));
}

static void exitLink()
{
  s_mode = Mode::Vt100;
  spikeLinkRxReset(&s_rx);
  s_enterUsb.reset();
  s_enterOtto.reset();
  spikeLog("MODE -> VT100\r\n");
}

static void handleLinkFrame()
{
  s_framesOk++;
  spikeLog("RX frame ch=%02X cmd=%02X seq=%u len=%u\r\n",
           s_rx.ch, s_rx.cmd, (unsigned)s_rx.seq, (unsigned)s_rx.len);
  if (s_rx.ch == SPIKE_CH_LINK && s_rx.cmd == SPIKE_LINK_PING) {
    sendFrameBoth(SPIKE_CH_LINK, SPIKE_LINK_PONG, s_rx.payload, s_rx.len);
    s_pongCount++;
    spikeLog("TX PONG\r\n");
  } else if (s_rx.ch == SPIKE_CH_LINK && s_rx.cmd == SPIKE_LINK_EXIT) {
    exitLink();
  }
  s_rx.frame_ready = false;
}

static void onVt100ByteFromUsb(uint8_t c)
{
  if (c == '!') {
    enterLink();
    return;
  }
  if (c == '$') {
    spikeLog("status mode=%s frames=%u pongs=%u\r\n",
             s_mode == Mode::Link ? "LINK" : "VT100",
             (unsigned)s_framesOk, (unsigned)s_pongCount);
    return;
  }
  if (s_enterUsb.feed(c)) {
    enterLink();
    return;
  }
  OttoSerial.write(c);
}

static void onVt100ByteFromOtto(uint8_t c)
{
  if (s_enterOtto.feed(c)) {
    enterLink();
    return;
  }
  Serial.write(c);
}

void setup()
{
  Serial.begin(115200);
  delay(800);
  OttoSerial.begin(115200, SERIAL_8N1, SPIKE_OTTO_UART_RX, SPIKE_OTTO_UART_TX);
  spikeLog("\r\n=== SPIKE D: VT100 <-> Otto Link ===\r\n");
  spikeLog("Otto UART RX=%d TX=%d\r\n", SPIKE_OTTO_UART_RX, SPIKE_OTTO_UART_TX);
  spikeLog("USB: ! enter Link, $ status; or CSI ?7700h; or host script\r\n");
  spikeLogHeap("boot");
}

void loop()
{
  while (Serial.available()) {
    int ci = Serial.read();
    if (ci < 0)
      break;
    uint8_t c = (uint8_t)ci;
    if (s_mode == Mode::Vt100)
      onVt100ByteFromUsb(c);
    else if (spikeLinkRxByte(&s_rx, c))
      handleLinkFrame();
  }

  while (OttoSerial.available()) {
    int ci = OttoSerial.read();
    if (ci < 0)
      break;
    uint8_t c = (uint8_t)ci;
    if (s_mode == Mode::Vt100)
      onVt100ByteFromOtto(c);
    else if (spikeLinkRxByte(&s_rx, c))
      handleLinkFrame();
  }
}
