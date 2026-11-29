/*
 * Spike C — H3 text surface <-> graphics canvas without reboot
 *
 * Boot: VGATextController + simple on-screen banner (no full Terminal VT100).
 * On USB Serial key 'g': tear down text, bring up VGA4Controller viewport.
 * On USB Serial key 't': tear down gfx, bring text back.
 * Repeat; report failures / heap.
 *
 * Requires FabGL. PS/2 optional (not required for this spike).
 * Flash: ./devices/vga32/spikes/build-spike.sh spike_c_switch upload
 */
#include "fabgl.h"
#include "spike_common.h"

enum class Surface : uint8_t { None, Text, Gfx };

static Surface s_surf = Surface::None;
static uint32_t s_switches = 0;
static uint32_t s_failures = 0;

fabgl::VGATextController * s_text = nullptr;
fabgl::VGA4Controller *    s_gfx  = nullptr;
fabgl::Terminal *          s_term = nullptr;

static void endText()
{
  if (s_term) {
    s_term->end();
    delete s_term;
    s_term = nullptr;
  }
  if (s_text) {
    s_text->end();
    delete s_text;
    s_text = nullptr;
  }
  s_surf = Surface::None;
}

static void endGfx()
{
  if (s_gfx) {
    s_gfx->end();
    delete s_gfx;
    s_gfx = nullptr;
  }
  s_surf = Surface::None;
}

static bool beginText()
{
  endGfx();
  endText();
  spikeLogHeap("pre-text");
  s_text = new fabgl::VGATextController();
  if (!s_text) {
    spikeLog("text: alloc FAIL\r\n");
    return false;
  }
  s_text->begin();
  s_text->setResolution();
  s_term = new fabgl::Terminal();
  if (!s_term) {
    spikeLog("term: alloc FAIL\r\n");
    endText();
    return false;
  }
  s_term->begin(s_text);
  s_term->connectLocally();
  s_term->clear();
  s_term->printf("SPIKE C TEXT surface\r\n");
  s_term->printf("USB Serial: g=gfx  t=text  s=status\r\n");
  s_surf = Surface::Text;
  spikeLogHeap("post-text");
  spikeLog("surface=TEXT ok\r\n");
  return true;
}

static bool beginGfx()
{
  endText();
  endGfx();
  spikeLogHeap("pre-gfx");
  s_gfx = new fabgl::VGA4Controller();
  if (!s_gfx) {
    spikeLog("gfx: alloc FAIL\r\n");
    return false;
  }
  s_gfx->begin();
  s_gfx->setResolution(VGA_640x480_60Hz, SPIKE_FB_W, SPIKE_FB_H);
  fabgl::Canvas cv(s_gfx);
  cv.setBrushColor(Color::Blue);
  cv.clear();
  cv.setPenColor(Color::White);
  cv.drawText(8, 8, "SPIKE C GFX");
  cv.drawText(8, 24, "Serial: t=text");
  s_surf = Surface::Gfx;
  spikeLogHeap("post-gfx");
  spikeLog("surface=GFX ok viewport %dx%d\r\n",
           s_gfx->getViewPortWidth(), s_gfx->getViewPortHeight());
  return true;
}

void setup()
{
  Serial.begin(115200);
  delay(800);
  spikeLog("\r\n=== SPIKE C: text <-> gfx switch (FabGL) ===\r\n");
  spikeLogHeap("boot");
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
      bool ok = beginGfx();
      s_switches++;
      if (!ok)
        s_failures++;
      spikeLog("switch#%u to GFX %s (failures=%u)\r\n",
               (unsigned)s_switches, ok ? "OK" : "FAIL", (unsigned)s_failures);
    } else if (c == 't' || c == 'T') {
      bool ok = beginText();
      s_switches++;
      if (!ok)
        s_failures++;
      spikeLog("switch#%u to TEXT %s (failures=%u)\r\n",
               (unsigned)s_switches, ok ? "OK" : "FAIL", (unsigned)s_failures);
    } else if (c == 's' || c == 'S') {
      spikeLog("status surf=%u switches=%u failures=%u\r\n",
               (unsigned)s_surf, (unsigned)s_switches, (unsigned)s_failures);
      spikeLogHeap("status");
      if (s_switches >= 20 && s_failures == 0)
        spikeLog("RESULT H3: GO (indicative, >=20 clean switches)\r\n");
      else if (s_failures)
        spikeLog("RESULT H3: NO-GO (failures>0) — consider Path B reboot\r\n");
    }
  }
  delay(10);
}
