/*
 * Stop FabGL VGATextController scanout (no public end() in FabGL 1.0.9).
 * Separate TU so we can open private members without affecting other files.
 */
#include <freertos/FreeRTOS.h>
#include <freertos/task.h>
#include <esp_heap_caps.h>
#include <esp_intr_alloc.h>

#define private public
#include "dispdrivers/vgatextcontroller.h"
#undef private

#include "otto_vga_text_end.h"

void ottoVgaTextControllerStop(fabgl::VGATextController * ctrl)
{
  if (!ctrl)
    return;
  if (ctrl->m_DMABuffers) {
    ctrl->m_GPIOStream.stop();
    vTaskDelay(pdMS_TO_TICKS(30));
    if (ctrl->m_isr_handle) {
      esp_intr_free(ctrl->m_isr_handle);
      ctrl->m_isr_handle = nullptr;
    }
    ctrl->freeBuffers();
  }
  if (ctrl->m_charData) {
    heap_caps_free((void *)ctrl->m_charData);
    ctrl->m_charData = nullptr;
  }
  ctrl->m_map = nullptr;
}
