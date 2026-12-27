/*
 * Spike B — H2 VGA path at target logical resolution
 *
 * Uses FabGL VGA4Controller (4 colours) with viewport 256x192 on 640x480
 * timings — pragmatic gate for "gfx RAM + scanout". A pure non-FabGL driver
 * is a follow-up if this GO and Path U still wants to leave FabGL.
 *
 * Requires: FabGL library (same as OttoTerminal).
 * Flash: ./src/devices/vga32/spikes/build-spike.sh spike_b_vga upload
 * Metrics: USB Serial 115200
 */
#include "fabgl.h"
#include "spike_common.h"

#if __has_include("spike_config.h")
#include "spike_config.h"
#endif

fabgl::VGA4Controller DisplayController;
fabgl::Canvas         Canvas(&DisplayController);

static void drawTestPattern()
{
  int w = DisplayController.getViewPortWidth();
  int h = DisplayController.getViewPortHeight();
  Canvas.setBrushColor(Color::Black);
  Canvas.clear();
  Color cols[] = { Color::Black, Color::Red, Color::Green, Color::Blue };
  int bw = (w > 0) ? (w / 4) : 1;
  for (int i = 0; i < 4; ++i) {
    Canvas.setBrushColor(cols[i]);
    Canvas.fillRectangle(i * bw, 0, (i + 1) * bw - 1, h - 1);
  }
  Canvas.setPenColor(Color::White);
  Canvas.drawText(8, 8, "SPIKE B VGA4 256x192");
  Canvas.drawRectangle(0, 0, w - 1, h - 1);
}

void setup()
{
  Serial.begin(115200);
  delay(800);
  spikeLog("\r\n=== SPIKE B: FabGL VGA4Controller viewport %ux%u ===\r\n",
           SPIKE_FB_W, SPIKE_FB_H);
  spikeLogHeap("boot");

  DisplayController.begin();
  spikeLogHeap("after-begin");

  DisplayController.setResolution(VGA_640x480_60Hz, SPIKE_FB_W, SPIKE_FB_H);
  int vw = DisplayController.getViewPortWidth();
  int vh = DisplayController.getViewPortHeight();
  bool ok = (vw > 0 && vh > 0);
  spikeLog("setResolution(VGA_640x480_60Hz, %d, %d) viewport now %d x %d\r\n",
           SPIKE_FB_W, SPIKE_FB_H, vw, vh);
  spikeLogHeap("after-resolution");

  if (ok)
    drawTestPattern();
  spikeLogHeap("after-pattern");

  SpikeHeapSnap s{};
  spikeHeapSnap(&s);
  bool go = ok && spikeGoNoGoHeap(&s, 40, 16);
  spikeLog("\r\nRESULT H2 (FabGL path): %s — visually confirm bars on VGA monitor\r\n",
           go ? "GO (indicative)" : "NO-GO / MARGINAL");
  spikeLog("Note: non-FabGL VGA driver not exercised here; see spikes/README.md\r\n");
}

void loop()
{
  static uint32_t last;
  if (millis() - last > 5000) {
    last = millis();
    spikeLogHeap("soak");
  }
  delay(50);
}
