#pragma once

namespace fabgl {
class VGATextController;
}

/** Halt I2S/DMA/ISR for a live VGATextController so VGA4 can take the pins. */
void ottoVgaTextControllerStop(fabgl::VGATextController * ctrl);
