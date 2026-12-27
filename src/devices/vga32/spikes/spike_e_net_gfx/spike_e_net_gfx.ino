/*
 * Spike E — H5 NET + graphics together
 *
 * VGA4Controller 256x192 + WiFi STA + HTTPS GET while animating canvas.
 * Also answers NET.STATUS / NET.HTTP_REQ style frames on USB (lab) after '!' Link.
 *
 * Run only after A–D look promising.
 * Config: spike_config.h with WiFi + URL
 * Flash: ./src/devices/vga32/spikes/build-spike.sh spike_e_net_gfx upload
 */
#include <WiFi.h>
#include <WiFiClientSecure.h>
#include "fabgl.h"
#include "spike_common.h"

#if __has_include("spike_config.h")
#include "spike_config.h"
#endif

#ifndef SPIKE_WIFI_SSID
#define SPIKE_WIFI_SSID ""
#define SPIKE_WIFI_PASSWORD ""
#endif
#ifndef SPIKE_HTTP_URL
#define SPIKE_HTTP_URL \
  "https://raw.githubusercontent.com/vittorio-nardone/custom-sap/master/roms/apps/catalog.json"
#endif

fabgl::VGA4Controller DisplayController;
fabgl::Canvas         Canvas(&DisplayController);

static uint32_t s_httpBytes = 0;
static uint32_t s_httpMs = 0;
static bool s_wifiOk = false;
static int s_frame = 0;

enum class Mode : uint8_t { Gfx, Link };
static Mode s_mode = Mode::Gfx;
static SpikeLinkRx s_rx;
static uint8_t s_seq = 1;

static bool wifiConnect()
{
  if (SPIKE_WIFI_SSID[0] == '\0' || strcmp(SPIKE_WIFI_SSID, "YOUR_SSID") == 0) {
    spikeLog("WiFi: configure spike_config.h\r\n");
    return false;
  }
  WiFi.persistent(false);
  WiFi.mode(WIFI_STA);
  WiFi.setSleep(true);
  WiFi.begin(SPIKE_WIFI_SSID, SPIKE_WIFI_PASSWORD);
  uint32_t t0 = millis();
  while (WiFi.status() != WL_CONNECTED && millis() - t0 < 20000)
    delay(200);
  return WiFi.status() == WL_CONNECTED;
}

static bool httpGet()
{
  String url = SPIKE_HTTP_URL;
  if (!url.startsWith("https://"))
    return false;
  String rest = url.substring(8);
  int slash = rest.indexOf('/');
  String host = slash < 0 ? rest : rest.substring(0, slash);
  String path = slash < 0 ? "/" : rest.substring(slash);

  WiFiClientSecure client;
  client.setInsecure();
  uint32_t t0 = millis();
  if (!client.connect(host.c_str(), 443))
    return false;
  client.printf("GET %s HTTP/1.0\r\nHost: %s\r\nConnection: close\r\n\r\n",
                path.c_str(), host.c_str());
  s_httpBytes = 0;
  while (client.connected() || client.available()) {
    while (client.available()) {
      client.read();
      s_httpBytes++;
      if (s_httpBytes > 65536)
        break;
    }
    if (s_httpBytes > 65536)
      break;
    delay(1);
  }
  client.stop();
  s_httpMs = millis() - t0;
  return s_httpBytes > 0;
}

static void drawHud()
{
  Canvas.setBrushColor(Color::Black);
  Canvas.clear();
  Canvas.setPenColor(Color::Green);
  char line[48];
  snprintf(line, sizeof(line), "SPIKE E f=%d", s_frame);
  Canvas.drawText(4, 4, line);
  snprintf(line, sizeof(line), "WiFi %s", s_wifiOk ? "UP" : "DOWN");
  Canvas.drawText(4, 20, line);
  snprintf(line, sizeof(line), "HTTP %u B %u ms", (unsigned)s_httpBytes, (unsigned)s_httpMs);
  Canvas.drawText(4, 36, line);
  // moving bar — jitter visible during HTTP
  int x = (s_frame * 3) % (SPIKE_FB_W - 20);
  Canvas.setBrushColor(Color::Red);
  Canvas.fillRectangle(x, SPIKE_FB_H - 16, x + 20, SPIKE_FB_H - 4);
}

static void sendFrameUsb(uint8_t ch, uint8_t cmd, const uint8_t * payload, uint8_t len)
{
  uint8_t buf[8 + 250];
  size_t n = spikeBuildFrame(buf, sizeof(buf), 0x10, ch, cmd, s_seq++, payload, len);
  if (n)
    Serial.write(buf, n);
}

void setup()
{
  Serial.begin(115200);
  delay(800);
  spikeLog("\r\n=== SPIKE E: NET + GFX ===\r\n");
  spikeLogHeap("boot");

  DisplayController.begin();
  DisplayController.setResolution(VGA_640x480_60Hz, SPIKE_FB_W, SPIKE_FB_H);
  spikeLogHeap("after-vga");

  s_wifiOk = wifiConnect();
  spikeLog("WiFi: %s\r\n", s_wifiOk ? "OK" : "FAIL");
  spikeLogHeap("after-wifi");

  drawHud();
  if (s_wifiOk) {
    spikeLog("HTTP during gfx...\r\n");
    bool ok = httpGet();
    spikeLog("HTTP: %s bytes=%u ms=%u\r\n", ok ? "OK" : "FAIL",
             (unsigned)s_httpBytes, (unsigned)s_httpMs);
    spikeLogHeap("after-http");
    drawHud();
  }

  SpikeHeapSnap s{};
  spikeHeapSnap(&s);
  bool go = s_wifiOk && s_httpBytes > 0 && spikeGoNoGoHeap(&s, 30, 12);
  spikeLog("RESULT H5: %s\r\n", go ? "GO (indicative)" : "NO-GO / MARGINAL");
  spikeLog("USB: h=HTTP again  !=Link NET.STATUS demo  $=heap\r\n");
}

void loop()
{
  s_frame++;
  if ((s_frame % 2) == 0)
    drawHud();

  while (Serial.available()) {
    int ci = Serial.read();
    if (ci < 0)
      break;
    uint8_t c = (uint8_t)ci;
    if (s_mode == Mode::Gfx) {
      if (c == 'h' || c == 'H') {
        if (s_wifiOk)
          httpGet();
        drawHud();
        spikeLogHeap("post-http");
      } else if (c == '!') {
        s_mode = Mode::Link;
        spikeLinkRxReset(&s_rx);
        spikeLog("MODE LINK (USB frames)\r\n");
        uint8_t st[3] = { s_wifiOk ? 1 : 0, (uint8_t)(WiFi.RSSI() & 0xFF), 0 };
        sendFrameUsb(SPIKE_CH_NET, SPIKE_NET_STATUS, st, 3);
      } else if (c == '$') {
        spikeLogHeap("usb");
      }
    } else {
      if (c == '#') {
        s_mode = Mode::Gfx;
        spikeLog("MODE GFX\r\n");
      } else if (spikeLinkRxByte(&s_rx, c)) {
        if (s_rx.ch == SPIKE_CH_NET && s_rx.cmd == SPIKE_NET_STATUS) {
          uint8_t st[3] = { s_wifiOk ? 1 : 0, (uint8_t)(WiFi.RSSI() & 0xFF), 0 };
          sendFrameUsb(SPIKE_CH_NET, SPIKE_NET_STATUS, st, 3);
        } else if (s_rx.ch == SPIKE_CH_NET && s_rx.cmd == SPIKE_NET_HTTP_REQ) {
          if (s_wifiOk)
            httpGet();
          uint8_t resp[6];
          resp[0] = (uint8_t)(s_httpBytes & 0xFF);
          resp[1] = (uint8_t)((s_httpBytes >> 8) & 0xFF);
          resp[2] = (uint8_t)((s_httpBytes >> 16) & 0xFF);
          resp[3] = (uint8_t)((s_httpBytes >> 24) & 0xFF);
          resp[4] = (uint8_t)(s_httpMs & 0xFF);
          resp[5] = (uint8_t)((s_httpMs >> 8) & 0xFF);
          sendFrameUsb(SPIKE_CH_NET, SPIKE_NET_HTTP_RESP, resp, 6);
          drawHud();
        }
        s_rx.frame_ready = false;
      }
    }
  }
  delay(16);
}
