/*
 * Spike C — H3 text surface <-> graphics canvas without reboot
 *
 * Uses one FabGL VGA4Controller (256x192 viewport on 640x480) for both
 * surfaces — realistic Path U approach. VGATextController is not torn down
 * here: FabGL 1.0.9 has no end() and an incomplete destructor (DMA/I2S leak),
 * so a true text-controller <-> VGA4 swap is not a fair lab gate.
 *
 * Text: fabgl::Terminal on the bitmapped controller (no connectLocally —
 * that requires PS2Controller and null-derefs without it).
 * Gfx: Terminal.end(), then Canvas pattern.
 *
 * USB Serial: g=gfx  t=text  s=status
 * Flash: ./src/devices/vga32/spikes/build-spike.sh spike_c_switch upload
 */
#include "fabgl.h"
#include "spike_common.h"

enum class Surface : uint8_t { None, Text, Gfx };

static Surface s_surf = Surface::None;
static uint32_t s_switches = 0;
static uint32_t s_failures = 0;
static uint32_t s_lastSwitchMs = 0;

fabgl::VGA4Controller DisplayController;
fabgl::Terminal *     s_term = nullptr;

static void endText()
{
  if (s_term) {
    s_term->end();
    delete s_term;
    s_term = nullptr;
  }
  if (s_surf == Surface::Text)
    s_surf = Surface::None;
}

static bool beginText()
{
  endText();
  spikeLogHeap("pre-text");

  s_term = new fabgl::Terminal();
  if (!s_term) {
    spikeLog("term: alloc FAIL\r\n");
    return false;
  }

  // Do NOT call connectLocally() — needs PS2Controller; null keyboard crashes.
  if (!s_term->begin(&DisplayController)) {
    spikeLog("term: begin FAIL\r\n");
    delete s_term;
    s_term = nullptr;
    return false;
  }

  s_term->clear();
  s_term->printf("SPIKE C TEXT surface (Terminal on VGA4)\r\n");
  s_term->printf("USB Serial: g=gfx  t=text  s=status\r\n");
  s_term->printf("switches so far: %u\r\n", (unsigned)s_switches);
  s_surf = Surface::Text;
  spikeLogHeap("post-text");
  spikeLog("surface=TEXT ok\r\n");
  return true;
}

static bool beginGfx()
{
  endText();
  spikeLogHeap("pre-gfx");

  fabgl::Canvas cv(&DisplayController);
  cv.setBrushColor(Color::Blue);
  cv.clear();
  cv.setPenColor(Color::White);
  cv.drawText(8, 8, "SPIKE C GFX");
  cv.drawText(8, 24, "Serial: t=text");

  Color cols[] = { Color::Black, Color::Red, Color::Green, Color::Yellow };
  int w = DisplayController.getViewPortWidth();
  int h = DisplayController.getViewPortHeight();
  int bw = (w > 0) ? (w / 4) : 1;
  for (int i = 0; i < 4; ++i) {
    cv.setBrushColor(cols[i]);
    cv.fillRectangle(i * bw, h / 2, (i + 1) * bw - 1, h - 1);
  }

  s_surf = Surface::Gfx;
  spikeLogHeap("post-gfx");
  spikeLog("surface=GFX ok viewport %dx%d\r\n",
           DisplayController.getViewPortWidth(),
           DisplayController.getViewPortHeight());
  return true;
}

void setup()
{
  Serial.begin(115200);
  delay(800);
  spikeLog("\r\n=== SPIKE C: text <-> gfx switch (FabGL VGA4 + Terminal) ===\r\n");
  spikeLogHeap("boot");

  DisplayController.begin();
  DisplayController.setResolution(VGA_640x480_60Hz, SPIKE_FB_W, SPIKE_FB_H);
  spikeLog("VGA4 viewport %dx%d\r\n",
           DisplayController.getViewPortWidth(),
           DisplayController.getViewPortHeight());
  spikeLogHeap("after-vga");

  if (!beginText()) {
    s_failures++;
    spikeLog("RESULT H3: FAIL at initial text\r\n");
  }
}

void loop()
{
  if (Serial.available()) {
    char c = (char)Serial.read();
    if (c == 'g' || c == 'G') {
      uint32_t t0 = millis();
      bool ok = beginGfx();
      s_lastSwitchMs = millis() - t0;
      s_switches++;
      if (!ok)
        s_failures++;
      spikeLog("switch#%u to GFX %s in %u ms (failures=%u)\r\n",
               (unsigned)s_switches, ok ? "OK" : "FAIL",
               (unsigned)s_lastSwitchMs, (unsigned)s_failures);
    } else if (c == 't' || c == 'T') {
      uint32_t t0 = millis();
      bool ok = beginText();
      s_lastSwitchMs = millis() - t0;
      s_switches++;
      if (!ok)
        s_failures++;
      spikeLog("switch#%u to TEXT %s in %u ms (failures=%u)\r\n",
               (unsigned)s_switches, ok ? "OK" : "FAIL",
               (unsigned)s_lastSwitchMs, (unsigned)s_failures);
    } else if (c == 's' || c == 'S') {
      spikeLog("status surf=%u switches=%u failures=%u last_ms=%u\r\n",
               (unsigned)s_surf, (unsigned)s_switches, (unsigned)s_failures,
               (unsigned)s_lastSwitchMs);
      spikeLogHeap("status");
      if (s_switches >= 20 && s_failures == 0)
        spikeLog("RESULT H3: GO (indicative, >=20 clean switches)\r\n");
      else if (s_failures)
        spikeLog("RESULT H3: NO-GO (failures>0) — consider Path B reboot\r\n");
      else
        spikeLog("RESULT H3: need >=20 switches (now %u)\r\n",
                 (unsigned)s_switches);
    }
  }
  delay(10);
}
