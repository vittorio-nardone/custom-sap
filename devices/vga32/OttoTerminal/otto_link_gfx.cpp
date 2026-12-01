#include "otto_link_gfx.h"

#include "otto_link.h"
#include "otto_vga_text_end.h"

#include <freertos/FreeRTOS.h>
#include <freertos/task.h>
#include <string.h>

static fabgl::VGA4Controller s_gfx;
static bool                  s_active = false;

bool ottoLinkGfxActive()
{
  return s_active;
}

bool ottoLinkGfxEnter(fabgl::VGATextController * textCtrl, fabgl::Terminal * term)
{
  if (s_active)
    return true;
  if (!textCtrl || !term)
    return false;

  term->end();
  ottoVgaTextControllerStop(textCtrl);
  vTaskDelay(pdMS_TO_TICKS(20));

  s_gfx.begin();
  s_gfx.setResolution(VGA_640x480_60Hz, OttoLink::FB_W, OttoLink::FB_H);
  s_gfx.setPaletteItem(0, RGB888(0, 0, 0));
  s_gfx.setPaletteItem(1, RGB888(0, 255, 0));
  s_gfx.setPaletteItem(2, RGB888(255, 0, 0));
  s_gfx.setPaletteItem(3, RGB888(255, 255, 255));

  s_active = true;
  return true;
}

void ottoLinkGfxPresent(uint8_t const * fb2bpp)
{
  if (!s_active || !fb2bpp)
    return;
  int const w = s_gfx.getViewPortWidth();
  int const h = s_gfx.getViewPortHeight();
  if (w < OttoLink::FB_W || h < OttoLink::FB_H)
    return;

  // 2 bpp: 4 pixels/byte, MSB leftmost — matches FabGL VGA4 packing.
  int const rowBytes = OttoLink::FB_W / 4;
  for (int y = 0; y < OttoLink::FB_H; ++y) {
    uint8_t * dst = s_gfx.getScanline(y);
    if (!dst)
      continue;
    memcpy(dst, fb2bpp + (size_t)y * (size_t)rowBytes, (size_t)rowBytes);
  }
}

bool ottoLinkGfxLeave(fabgl::VGATextController * textCtrl, fabgl::Terminal * term,
                      fabgl::FontInfo const * font)
{
  if (!s_active)
    return true;
  if (!textCtrl || !term)
    return false;

  s_gfx.end();
  s_active = false;
  vTaskDelay(pdMS_TO_TICKS(20));

  textCtrl->begin();
  if (font)
    textCtrl->setFont(font);
  textCtrl->setResolution();

  term->begin(textCtrl);
  term->connectLocally();
  term->enableCursor(true);
  term->setBackgroundColor(Color::Black);
  term->setForegroundColor(Color::BrightWhite);
  return true;
}
