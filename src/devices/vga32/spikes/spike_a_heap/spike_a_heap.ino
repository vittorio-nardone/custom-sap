/*
 * Spike A — H1 memory budget
 * WiFi STA (+ optional HTTPS) + allocate 256x192x2bpp framebuffer.
 * No VGA / FabGL. Metrics on USB Serial @ 115200.
 *
 * Flash:  ./src/devices/vga32/spikes/build-spike.sh spike_a_heap upload
 * Config: copy ../spike_config.h.example -> spike_config.h (optional)
 */
#include <WiFi.h>
#include <WiFiClientSecure.h>
#include <esp_heap_caps.h>

#include "spike_common.h"

#if __has_include("spike_config.h")
#include "spike_config.h"
#endif

#ifndef SPIKE_WIFI_SSID
#define SPIKE_WIFI_SSID ""
#define SPIKE_WIFI_PASSWORD ""
#endif
#ifndef SPIKE_HTTP_URL
#define SPIKE_HTTP_URL ""
#endif

static void * s_fb = nullptr;
static const char * s_fbWhere = "none";
static uint32_t s_minInternal = UINT32_MAX;
static uint32_t s_minLargest = UINT32_MAX;
static uint32_t s_soakStartMs = 0;

static bool wifiConnect()
{
  if (SPIKE_WIFI_SSID[0] == '\0' || strcmp(SPIKE_WIFI_SSID, "YOUR_SSID") == 0) {
    spikeLog("WiFi: no SPIKE_WIFI_SSID in spike_config.h — skip connect\r\n");
    return false;
  }
  WiFi.persistent(false);
  WiFi.mode(WIFI_STA);
  WiFi.setSleep(true);
  spikeLog("WiFi: connecting to '%s'...\r\n", SPIKE_WIFI_SSID);
  WiFi.begin(SPIKE_WIFI_SSID, SPIKE_WIFI_PASSWORD);
  uint32_t t0 = millis();
  while (WiFi.status() != WL_CONNECTED && millis() - t0 < 20000)
    delay(200);
  if (WiFi.status() != WL_CONNECTED) {
    spikeLog("WiFi: FAILED\r\n");
    return false;
  }
  spikeLog("WiFi: OK ip=%s\r\n", WiFi.localIP().toString().c_str());
  return true;
}

static bool httpGetSample()
{
  if (SPIKE_HTTP_URL[0] == '\0') {
    spikeLog("HTTP: no SPIKE_HTTP_URL — skip\r\n");
    return false;
  }
  spikeLog("HTTP: GET %s\r\n", SPIKE_HTTP_URL);
  WiFiClientSecure client;
  client.setInsecure();
  // Parse host/path roughly for raw.githubusercontent.com style URLs
  String url = SPIKE_HTTP_URL;
  if (!url.startsWith("https://")) {
    spikeLog("HTTP: only https supported in spike\r\n");
    return false;
  }
  String rest = url.substring(8);
  int slash = rest.indexOf('/');
  String host = slash < 0 ? rest : rest.substring(0, slash);
  String path = slash < 0 ? "/" : rest.substring(slash);
  if (!client.connect(host.c_str(), 443)) {
    spikeLog("HTTP: connect failed\r\n");
    return false;
  }
  client.printf("GET %s HTTP/1.0\r\nHost: %s\r\nConnection: close\r\n\r\n",
                path.c_str(), host.c_str());
  uint32_t t0 = millis();
  while (client.connected() && !client.available() && millis() - t0 < 10000)
    delay(10);
  size_t n = 0;
  while (client.available() && n < 4096) {
    client.read();
    n++;
  }
  client.stop();
  spikeLog("HTTP: read %u bytes (capped)\r\n", (unsigned)n);
  return n > 0;
}

static void trackHeapMin()
{
  SpikeHeapSnap s{};
  spikeHeapSnap(&s);
  if (s.internal_free < s_minInternal)
    s_minInternal = s.internal_free;
  if (s.internal_largest < s_minLargest)
    s_minLargest = s.internal_largest;
}

void setup()
{
  Serial.begin(115200);
  delay(800);
  spikeLog("\r\n=== SPIKE A: heap + WiFi + FB %ux%u %ubpp (%u bytes) ===\r\n",
           SPIKE_FB_W, SPIKE_FB_H, SPIKE_FB_BPP, (unsigned)SPIKE_FB_BYTES);

  spikeLogHeap("boot");
  trackHeapMin();

  bool wifiOk = wifiConnect();
  spikeLogHeap("after-wifi");
  trackHeapMin();

  s_fb = spikeAllocFb(&s_fbWhere);
  spikeLog("FB: alloc %s (%u bytes) -> %s\r\n",
           s_fb ? "OK" : "FAIL", (unsigned)SPIKE_FB_BYTES, s_fbWhere);
  spikeLogHeap("after-fb");
  trackHeapMin();

  if (wifiOk)
    httpGetSample();
  spikeLogHeap("after-http");
  trackHeapMin();

  SpikeHeapSnap s{};
  spikeHeapSnap(&s);
  bool go = s_fb && spikeGoNoGoHeap(&s, 40, 16);
  spikeLog("\r\nRESULT H1: %s (need FB ok + INTERNAL free>=40KB largest>=16KB)\r\n",
           go ? "GO (indicative)" : "NO-GO / MARGINAL — record numbers in spike-results");
  spikeLog("Copy these lines into docs/otto-link-spike-results.md\r\n");
  s_soakStartMs = millis();
}

void loop()
{
  trackHeapMin();
  static uint32_t last;
  if (millis() - last > 5000) {
    last = millis();
    spikeLogHeap("soak");
    spikeLog("soak-min INTERNAL free=%u KB largest=%u KB (elapsed %u s)\r\n",
             (unsigned)(s_minInternal / 1024),
             (unsigned)(s_minLargest / 1024),
             (unsigned)((millis() - s_soakStartMs) / 1000));
  }
  delay(50);
}
