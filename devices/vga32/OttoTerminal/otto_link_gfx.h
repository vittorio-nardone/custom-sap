/*
 * Otto Link on-screen canvas (VGA4 256x192) — Path U Fase 2.
 * Switches away from VGATextController while gfxMode is active.
 */
#pragma once

#include "fabgl.h"

#include <stdint.h>

bool ottoLinkGfxActive();

/** Tear down text Terminal + VGATextController; bring up VGA4 viewport. */
bool ottoLinkGfxEnter(fabgl::VGATextController * textCtrl, fabgl::Terminal * term);

/** Blit logical 256x192 2bpp FB (same packing as FabGL VGA4) to the viewport. */
void ottoLinkGfxPresent(uint8_t const * fb2bpp);

/** Stop VGA4; restore VGATextController + Terminal (font before setResolution). */
bool ottoLinkGfxLeave(fabgl::VGATextController * textCtrl, fabgl::Terminal * term,
                      fabgl::FontInfo const * font);
