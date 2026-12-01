; @load-address 0x8400
; =====================================================
; Otto CHIP-8 v1 — VT100 + Otto Link DISP
; Binary: roms/apps/.../asm/chip8-v1.bin (versioned name for WiFi cache bust)
; =====================================================
; Runs classic CHIP-8 programs on Otto via serial VT100.
; If VGA32 answers Otto Link HELLO, display switches to DISP FB
; (64×32 scaled 4× → 256×128 centered on 256×192, colour 3 = on).
;
; Lib: lib/otto_link/ (approach A shared sources)
;
; Menu:
;   1  IBM Logo (built-in)
;   2  Self-test (draw + halt)
;   3  Run ROM already at CHIP-8 0x200 (mem @ 0xD200)
;   Q  Quit
;
; In-game:
;   Hex pad → 1234 / QWER / ASDF / ZXCV  (and 0-9,A-F)
;   P pause · ESC quit to menu
;
; Display: 64×32 XOR framebuffer, dirty-row VT100 redraw.
; Timers: Otto INT_TIMER @ 10 Hz → DT/ST decremented by 6
;         (~60 Hz CHIP-8 rate).
;
; Quirks (modern CHIP-8):
;   8XY6/E shift Vx (Vy ignored)
;   FX55/65 leave I unchanged
;   DRW wraps X/Y; VF=1 on erase
;   Opcode 0000 = emulator halt (self-test)
;
; ABI: v1.2.101+ (ACIA poll + VT100 + timer only).
; =====================================================

#include "../assembly/ruledef.asm"
#include "../kernel/symbols.asm"
#include "../lib/otto_link/otto_link_consts.asm"

#bankdef ram
{
    #addr 0x8400
    #size 0x6C00
    #outp 0
}

; --- Geometry (VT100 1-based) ---
#const SCR_TOP = 2
#const SCR_LEFT = 2
#const DISP_W = 64
#const DISP_H = 32
#const DISP_BYTES = 256

; CHIP-8 memory lives at 0xD000..0xDFFF (4 KB)
#const CHIP8_BASE_HI = 0xD0
#const CHIP8_RAM = 0xD000
#const CHIP8_ENTRY = 0x0200

; How many CHIP-8 ops between I/O / redraw passes
#const BATCH_OPS = 40
; DT/ST ticks to subtract per Otto 10 Hz tick (~60 Hz)
#const TIMER_STEP = 6

#bank ram

    jmp start

; =====================================================
; BSS — page-aligned where indexed access matters
; =====================================================
#addr 0x8500

; V0..VF (16)
vregs:
    #res 16

; Key state 0..F (nonzero = down)
keys:
    #res 16

; Display bitplanes: 32 rows × 8 bytes (MSB = leftmost pixel)
display:
    #res DISP_BYTES

; Dirty row flags (32 bytes, 1 = need redraw)
dirty:
    #res 32

; Call stack: 16 entries, MSB then LSB (CHIP-8 return PC)
c8_stack:
    #res 32

; --- Scalars ---
pc_hi:          #d 0x00
pc_lo:          #d 0x00
i_hi:           #d 0x00
i_lo:           #d 0x00
sp:             #d 0x00
dt:             #d 0x00
st:             #d 0x00

op_hi:          #d 0x00
op_lo:          #d 0x00
nib_x:          #d 0x00
nib_y:          #d 0x00
nib_n:          #d 0x00
kk:             #d 0x00
nnn_hi:         #d 0x00
nnn_lo:         #d 0x00

reg_x:          #d 0x00
reg_y:          #d 0x00
tmp0:           #d 0x00
tmp1:           #d 0x00
tmp2:           #d 0x00
tmp3:           #d 0x00

draw_x:         #d 0x00
draw_y:         #d 0x00
draw_n:         #d 0x00
sprite_row:     #d 0x00
pix_x:          #d 0x00
pix_byte:       #d 0x00
pix_mask:       #d 0x00
collision:      #d 0x00

rng_state:      #d 0x00
last_tick:      #d 0x00
batch_left:     #d 0x00
need_redraw:    #d 0x00
link_mode:      #d 0x00          ; 1 = Otto Link DISP backend active
paused:         #d 0x00
quit_emu:       #d 0x00
halted:         #d 0x00
waiting_key:    #d 0x00
wait_reg:       #d 0x00
sound_armed:    #d 0x00
exit_on_halt:   #d 0x00          ; 1 = self-test → RTS after halt
pack_out:       #d 0x00          ; 2bpp pack scratch

row_y:          #d 0x00
col_x:          #d 0x00
byte_i:         #d 0x00
bit_i:          #d 0x00
copy_len:       #d 0x00
copy_src_hi:    #d 0x00
copy_src_lo:    #d 0x00

; =====================================================
; Entry / menu
; =====================================================
#addr 0x8700
start:
    ; Timer (CHIP-8 DT/ST) + serial RX IRQ (Otto Link HELLO / INPUT frames).
    ; Timer-only mask left HELLO unread → VGA32 in Link, Otto in VT100 = freeze.
    lda INT_TIMER
    ora INT_EXTINT2
    tai
    cli

    jsr hide_cursor
    jsr seed_rng

menu:
    lda 0x00
    sta quit_emu
    sta halted
    sta paused
    sta waiting_key

    jsr VT100_ERASE_SCREEN
    jsr VT100_CURSOR_HOME
    jsr VT100_TEXT_RESET

    ldd menu_msg[15:8]
    lde menu_msg[7:0]
    jsr ACIA_SEND_STRING

.menu_wait:
    jsr ACIA_READ_CHAR
    cmp "q"
    beq quit_to_kernel
    cmp "Q"
    beq quit_to_kernel
    cmp "1"
    beq rom_ibm
    cmp "2"
    beq rom_test
    cmp "3"
    beq rom_mem
    jmp .menu_wait

rom_ibm:
    lda 0x00
    sta exit_on_halt
    ldd ibm_rom[15:8]
    lde ibm_rom[7:0]
    lda ibm_rom_len
    sta copy_len
    jsr load_builtin_rom
    jmp run_emulator

rom_test:
    lda 0x01
    sta exit_on_halt
    ldd test_rom[15:8]
    lde test_rom[7:0]
    lda test_rom_len
    sta copy_len
    jsr load_builtin_rom
    jmp run_emulator

rom_mem:
    lda 0x00
    sta exit_on_halt
    ; Use whatever is already in CHIP-8 RAM @ 0x200 (e.g. XMODEM to 0xD200)
    jsr reset_cpu_keep_mem
    jmp run_emulator

quit_to_kernel:
    jsr end_link_session
    jsr VT100_TEXT_RESET
    jsr show_cursor
    jsr VT100_ERASE_SCREEN
    ldd bye_msg[15:8]
    lde bye_msg[7:0]
    jsr ACIA_SEND_STRING
    rts

; =====================================================
; Load built-in ROM bytes into CHIP-8 mem @ 0x200
; D:E = source, copy_len = byte count
; =====================================================
load_builtin_rom:
    ste copy_src_lo
    std copy_src_hi
    jsr clear_chip8_mem
    jsr install_font
    lda copy_src_lo
    sta tmp0
    lda copy_src_hi
    sta tmp1
    lda 0xD2
    sta tmp2
    lda 0x00
    sta tmp3
.copy_bytes:
    ; load from src
    lda tmp1
    tad
    lda tmp0
    tae
    ldy 0x00
    ldx 0x00
    lda yde,x
    sta pix_byte
    ; bump src
    inc tmp0
    bne .src_ok
    inc tmp1
.src_ok:
    ; store to dest
    lda tmp2
    tad
    lda tmp3
    tae
    lda pix_byte
    ldy 0x00
    ldx 0x00
    sta yde,x
    inc tmp3
    bne .dst_ok
    inc tmp2
.dst_ok:
    dec copy_len
    lda copy_len
    bne .copy_bytes
    jsr reset_cpu_keep_mem
    rts

; =====================================================
; Clear 4 KB CHIP-8 memory at 0xD000
; =====================================================
clear_chip8_mem:
    lda 0xD0
    sta tmp1
    lda 0x00
    sta tmp0
    lda 0x10                ; 16 pages
    sta tmp2
.page:
    lda tmp1
    tad
    lda 0x00
    tae
    ldx 0x00
    lda 0x00
.fill:
    sta de,x
    inx
    bne .fill
    inc tmp1
    dec tmp2
    bne .page
    rts

; =====================================================
; Install hex font at CHIP-8 0x000..0x04F
; =====================================================
install_font:
    ldd font_data[15:8]
    lde font_data[7:0]
    ste tmp0
    std tmp1
    lda 0xD0
    sta tmp2
    lda 0x00
    sta tmp3
    lda 80
    sta copy_len
.font_loop:
    lda tmp1
    tad
    lda tmp0
    tae
    ldy 0x00
    ldx 0x00
    lda yde,x
    sta pix_byte
    inc tmp0
    bne .fsrc
    inc tmp1
.fsrc:
    lda tmp2
    tad
    lda tmp3
    tae
    lda pix_byte
    ldy 0x00
    ldx 0x00
    sta yde,x
    inc tmp3
    bne .fdst
    inc tmp2
.fdst:
    dec copy_len
    bne .font_loop
    rts

; =====================================================
; Reset CPU state; keep memory (and font)
; =====================================================
reset_cpu_keep_mem:
    lda 0x00
    sta i_hi
    sta i_lo
    sta sp
    sta dt
    sta st
    sta paused
    sta quit_emu
    sta halted
    sta waiting_key
    sta sound_armed
    lda CHIP8_ENTRY[15:8]
    sta pc_hi
    lda CHIP8_ENTRY[7:0]
    sta pc_lo
    ; clear V and keys
    ldx 0x00
    lda 0x00
.clr_vk:
    sta vregs,x
    sta keys,x
    inx
    cpx 0x10
    bne .clr_vk
    jsr clear_display
    lda INT_TIMER_COUNTER_LSB
    sta last_tick
    lda 0x01
    sta need_redraw
    rts

clear_display:
    ldx 0x00
    lda 0x00
.cd1:
    sta display,x
    inx
    bne .cd1
    ldx 0x00
    lda 0x01
.cd2:
    sta dirty,x
    inx
    cpx DISP_H
    bne .cd2
    rts

seed_rng:
    lda INT_TIMER_COUNTER_LSB
    eor INT_TIMER_COUNTER_MSB
    bne .ok
    lda 0xA5
.ok:
    sta rng_state
    rts

; =====================================================
; Emulator main
; =====================================================
run_emulator:
    jsr try_link_session
    lda link_mode
    bne .skip_vt_frame
    jsr draw_static_frame
.skip_vt_frame:
    jsr redraw_all

.emu_loop:
    lda quit_emu
    bne .back_menu
    lda halted
    bne .halted_msg

    ; Keys are edge-latched for one frame (serial has no key-up)
    jsr clear_keys
    jsr poll_input
    lda quit_emu
    bne .back_menu

    lda paused
    bne .paused_frame

    jsr tick_timers
    jsr run_batch
    lda need_redraw
    beq .no_draw
    jsr redraw_dirty
    lda 0x00
    sta need_redraw
.no_draw:
    jsr short_delay
    jmp .emu_loop

.paused_frame:
    jsr short_delay
    jmp .emu_loop

.halted_msg:
    ldd 36
    lde 2
    jsr VT100_CURSOR_POSITION
    jsr VT100_FG_GREEN
    ldd halt_msg[15:8]
    lde halt_msg[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET
    ; Wait for a key, but do not spin forever if the serial
    ; buffer was already drained by poll_input (autorun tests).
    lda INT_TIMER_COUNTER_LSB
    sta last_tick
    lda 0x14                    ; ~2 s @ 10 Hz
    sta batch_left
.halt_wait:
    lda ACIA_CONTROL_STATUS_ADDR
    bit ACIA_STATUS_REG_RECEIVE_DATA_REGISTER_FULL
    beq .halt_tick
    lda ACIA_RW_DATA_ADDR       ; consume
    jmp .back_menu
.halt_tick:
    lda INT_TIMER_COUNTER_LSB
    cmp last_tick
    beq .halt_wait
    sta last_tick
    dec batch_left
    bne .halt_wait
    lda exit_on_halt
    bne quit_to_kernel
.back_menu:
    jsr end_link_session
    jmp menu

; =====================================================
; Timers (10 Hz Otto → ~60 Hz CHIP-8)
; =====================================================
tick_timers:
    lda INT_TIMER_COUNTER_LSB
    cmp last_tick
    beq .no_tick
    sta last_tick
    lda dt
    beq .dt_zero
    sec
    sbc TIMER_STEP
    bcs .dt_store
    lda 0x00
.dt_store:
    sta dt
.dt_zero:
    lda st
    beq .st_zero
    sec
    sbc TIMER_STEP
    bcs .st_store
    lda 0x00
.st_store:
    sta st
    lda st
    beq .st_zero
    ; beep once when sound starts
    lda sound_armed
    bne .st_zero
    lda 0x07
    jsr ACIA_SEND_CHAR
    lda 0x01
    sta sound_armed
    rts
.st_zero:
    lda st
    bne .done
    lda 0x00
    sta sound_armed
.done:
.no_tick:
    rts

; =====================================================
; Run BATCH_OPS instructions (or until wait/halt/quit)
; =====================================================
run_batch:
    lda BATCH_OPS
    sta batch_left
.batch:
    lda waiting_key
    beq .do_op
    jsr try_finish_wait_key
    lda waiting_key
    bne .batch_done
.do_op:
    lda halted
    ora quit_emu
    bne .batch_done
    jsr step_one
    dec batch_left
    bne .batch
.batch_done:
    rts

; =====================================================
; Fetch & execute one CHIP-8 instruction
; =====================================================
step_one:
    jsr fetch_op
    ; decode fields
    lda op_hi
    and 0x0F
    sta nib_x
    lda op_lo
    lsr a
    lsr a
    lsr a
    lsr a
    sta nib_y
    lda op_lo
    and 0x0F
    sta nib_n
    lda op_lo
    sta kk
    lda op_hi
    and 0x0F
    sta nnn_hi
    lda op_lo
    sta nnn_lo

    lda op_hi
    and 0xF0
    lsr a
    lsr a
    lsr a                   ; high nibble * 2 for table? need *2: already /8 from /16*2
    ; high nibble in A: better
    lda op_hi
    lsr a
    lsr a
    lsr a
    lsr a
    asl a                   ; *2
    tax
    jmp (op_table,x)

op_table:
    #d op0[15:8], op0[7:0]
    #d op1[15:8], op1[7:0]
    #d op2[15:8], op2[7:0]
    #d op3[15:8], op3[7:0]
    #d op4[15:8], op4[7:0]
    #d op5[15:8], op5[7:0]
    #d op6[15:8], op6[7:0]
    #d op7[15:8], op7[7:0]
    #d op8[15:8], op8[7:0]
    #d op9[15:8], op9[7:0]
    #d opA[15:8], opA[7:0]
    #d opB[15:8], opB[7:0]
    #d opC[15:8], opC[7:0]
    #d opD[15:8], opD[7:0]
    #d opE[15:8], opE[7:0]
    #d opF[15:8], opF[7:0]

fetch_op:
    ; DE = CHIP8_RAM + PC
    lda pc_hi
    clc
    adc CHIP8_BASE_HI
    tad
    lda pc_lo
    tae
    ldy 0x00
    ldx 0x00
    lda yde,x
    sta op_hi
    ; PC++
    inc pc_lo
    bne .f1
    inc pc_hi
.f1:
    lda pc_hi
    clc
    adc CHIP8_BASE_HI
    tad
    lda pc_lo
    tae
    lda yde,x
    sta op_lo
    inc pc_lo
    bne .f2
    inc pc_hi
.f2:
    rts

; --- helpers: Vx / Vy in A ---
load_vx:
    ldx nib_x
    lda vregs,x
    rts

store_vx:
    ldx nib_x
    sta vregs,x
    rts

load_vy:
    ldx nib_y
    lda vregs,x
    rts

; =====================================================
; 0xxx
; =====================================================
op0:
    lda op_hi
    cmp 0x00
    bne .sys_ignore
    lda op_lo
    cmp 0xE0
    beq .cls
    cmp 0xEE
    beq .ret
    ; 0000 → halt (self-test); other 0NNN ignored
    lda op_lo
    beq .halt
    rts
.halt:
    lda 0x01
    sta halted
    rts
.cls:
    jsr clear_display
    lda 0x01
    sta need_redraw
    rts
.ret:
    lda sp
    beq .ret_under
    dec sp
    lda sp
    asl a
    tax
    lda c8_stack,x
    sta pc_hi
    inx
    lda c8_stack,x
    sta pc_lo
.ret_under:
    rts
.sys_ignore:
    rts

; =====================================================
; 1NNN JP
; =====================================================
op1:
    lda nnn_hi
    sta pc_hi
    lda nnn_lo
    sta pc_lo
    rts

; =====================================================
; 2NNN CALL
; =====================================================
op2:
    lda sp
    cmp 0x10
    bcs .call_full
    asl a
    tax
    lda pc_hi
    sta c8_stack,x
    inx
    lda pc_lo
    sta c8_stack,x
    inc sp
    lda nnn_hi
    sta pc_hi
    lda nnn_lo
    sta pc_lo
.call_full:
    rts

; =====================================================
; 3XNN SE Vx, NN
; =====================================================
op3:
    jsr load_vx
    cmp kk
    bne .no3
    jsr skip_next
.no3:
    rts

; =====================================================
; 4XNN SNE Vx, NN
; =====================================================
op4:
    jsr load_vx
    cmp kk
    beq .no4
    jsr skip_next
.no4:
    rts

; =====================================================
; 5XY0 SE Vx, Vy
; =====================================================
op5:
    lda nib_n
    bne .bad5
    jsr load_vx
    sta tmp0
    jsr load_vy
    cmp tmp0
    bne .no5
    jsr skip_next
.no5:
.bad5:
    rts

; =====================================================
; 6XNN LD Vx, NN
; =====================================================
op6:
    lda kk
    jsr store_vx
    rts

; =====================================================
; 7XNN ADD Vx, NN
; =====================================================
op7:
    jsr load_vx
    clc
    adc kk
    jsr store_vx
    rts

; =====================================================
; 8XYn ALU
; =====================================================
op8:
    jsr load_vx
    sta reg_x
    jsr load_vy
    sta reg_y
    lda nib_n
    cmp 0x00
    beq .ld
    cmp 0x01
    beq .or
    cmp 0x02
    beq .and
    cmp 0x03
    beq .xor
    cmp 0x04
    beq .add
    cmp 0x05
    beq .sub
    cmp 0x06
    beq .shr
    cmp 0x07
    beq .subn
    cmp 0x0E
    beq .shl
    rts
.ld:
    lda reg_y
    jsr store_vx
    rts
.or:
    lda reg_x
    ora reg_y
    jsr store_vx
    rts
.and:
    lda reg_x
    and reg_y
    jsr store_vx
    rts
.xor:
    lda reg_x
    eor reg_y
    jsr store_vx
    rts
.add:
    lda reg_x
    clc
    adc reg_y
    jsr store_vx
    ldx 0x0F
    lda 0x00
    sta vregs,x
    bcc .add_done
    lda 0x01
    sta vregs,x
.add_done:
    rts
.sub:
    ; Vx = Vx - Vy; VF = 1 if Vx >= Vy
    lda reg_x
    cmp reg_y
    lda 0x00
    rol a                   ; C=1 if Vx>=Vy → A=1? wait CMP sets C if A>=mem
    ; After CMP reg_x vs reg_y: C=1 if reg_x >= reg_y
    ldx 0x0F
    lda 0x00
    sta vregs,x
    lda reg_x
    cmp reg_y
    bcc .sub_nb
    lda 0x01
    sta vregs,x
.sub_nb:
    lda reg_x
    sec
    sbc reg_y
    jsr store_vx
    rts
.shr:
    ; modern: Vx >>= 1; VF = old LSB
    ldx 0x0F
    lda reg_x
    and 0x01
    sta vregs,x
    lda reg_x
    lsr a
    jsr store_vx
    rts
.subn:
    ; Vx = Vy - Vx; VF = 1 if Vy >= Vx
    ldx 0x0F
    lda 0x00
    sta vregs,x
    lda reg_y
    cmp reg_x
    bcc .subn_nb
    lda 0x01
    sta vregs,x
.subn_nb:
    lda reg_y
    sec
    sbc reg_x
    jsr store_vx
    rts
.shl:
    ldx 0x0F
    lda reg_x
    asl a
    pha
    lda 0x00
    sta vregs,x
    bcc .shl_s
    lda 0x01
    sta vregs,x
.shl_s:
    pla
    jsr store_vx
    rts

; =====================================================
; 9XY0 SNE Vx, Vy
; =====================================================
op9:
    lda nib_n
    bne .bad9
    jsr load_vx
    sta tmp0
    jsr load_vy
    cmp tmp0
    beq .no9
    jsr skip_next
.no9:
.bad9:
    rts

; =====================================================
; ANNN LD I, NNN
; =====================================================
opA:
    lda nnn_hi
    sta i_hi
    lda nnn_lo
    sta i_lo
    rts

; =====================================================
; BNNN JP V0, NNN
; =====================================================
opB:
    lda vregs
    clc
    adc nnn_lo
    sta pc_lo
    lda nnn_hi
    adc 0x00
    and 0x0F
    sta pc_hi
    rts

; =====================================================
; CXNN RND Vx, NN
; =====================================================
opC:
    jsr next_rng
    and kk
    jsr store_vx
    rts

next_rng:
    lda rng_state
    beq .fix
    asl a
    bcc .rstore
    eor 0x1D
.rstore:
    sta rng_state
    eor INT_TIMER_COUNTER_LSB
    rts
.fix:
    lda 0x71
    sta rng_state
    rts

; =====================================================
; DXYN DRW
; =====================================================
opD:
    jsr load_vx
    and 0x3F                ; wrap X
    sta draw_x
    jsr load_vy
    and 0x1F                ; wrap Y
    sta draw_y
    lda nib_n
    sta draw_n
    lda 0x00
    sta collision
    sta sprite_row

.drw_rows:
    lda sprite_row
    cmp draw_n
    beq .drw_done

    ; sprite byte at I + sprite_row
    lda i_lo
    clc
    adc sprite_row
    sta tmp0
    lda i_hi
    adc 0x00
    and 0x0F
    clc
    adc CHIP8_BASE_HI
    tad
    lda tmp0
    tae
    ldy 0x00
    ldx 0x00
    lda yde,x
    sta pix_byte

    lda draw_y
    clc
    adc sprite_row
    and 0x1F
    sta row_y
    tax
    lda 0x01
    sta dirty,x

    lda 0x00
    sta bit_i
.drw_bits:
    lda pix_byte
    and 0x80
    beq .no_pix
    lda draw_x
    clc
    adc bit_i
    and 0x3F
    sta col_x
    jsr xor_pixel
.no_pix:
    lda pix_byte
    asl a
    sta pix_byte
    inc bit_i
    lda bit_i
    cmp 0x08
    bne .drw_bits

    inc sprite_row
    jmp .drw_rows

.drw_done:
    ldx 0x0F
    lda collision
    sta vregs,x
    lda 0x01
    sta need_redraw
    rts

; XOR pixel at (col_x, row_y); collision=1 if erased
xor_pixel:
    ; byte index = row_y * 8 + (col_x >> 3)
    lda row_y
    asl a
    asl a
    asl a
    sta tmp0
    lda col_x
    lsr a
    lsr a
    lsr a
    clc
    adc tmp0
    tax
    ; mask = 0x80 >> (col_x & 7)
    lda col_x
    and 0x07
    sta tmp1
    lda 0x80
    sta pix_mask
    lda tmp1
    beq .mask_ok
.shift_mask:
    lsr pix_mask
    dec tmp1
    bne .shift_mask
.mask_ok:
    lda display,x
    and pix_mask
    beq .was_clear
    lda 0x01
    sta collision
.was_clear:
    lda display,x
    eor pix_mask
    sta display,x
    rts

; =====================================================
; EX9E / EXA1
; =====================================================
opE:
    lda kk
    cmp 0x9E
    beq .skp
    cmp 0xA1
    beq .sknp
    rts
.skp:
    jsr load_vx
    and 0x0F
    tax
    lda keys,x
    beq .no_skp
    jsr skip_next
.no_skp:
    rts
.sknp:
    jsr load_vx
    and 0x0F
    tax
    lda keys,x
    bne .no_sknp
    jsr skip_next
.no_sknp:
    rts

; =====================================================
; FXxx
; =====================================================
opF:
    lda kk
    cmp 0x07
    beq .ld_dt
    cmp 0x0A
    beq .ld_key
    cmp 0x15
    beq .set_dt
    cmp 0x18
    beq .set_st
    cmp 0x1E
    beq .add_i
    cmp 0x29
    beq .font
    cmp 0x33
    beq .bcd
    cmp 0x55
    beq opF_st_mem
    cmp 0x65
    beq opF_ld_mem
    rts

.ld_dt:
    lda dt
    jsr store_vx
    rts

.ld_key:
    lda nib_x
    sta wait_reg
    lda 0x01
    sta waiting_key
    rts

.set_dt:
    jsr load_vx
    sta dt
    rts

.set_st:
    jsr load_vx
    sta st
    lda 0x00
    sta sound_armed
    rts

.add_i:
    jsr load_vx
    clc
    adc i_lo
    sta i_lo
    lda i_hi
    adc 0x00
    and 0x0F
    sta i_hi
    rts

.font:
    ; I = Vx * 5 (font base 0)
    jsr load_vx
    and 0x0F
    sta tmp0
    asl a
    asl a
    clc
    adc tmp0
    sta i_lo
    lda 0x00
    sta i_hi
    rts

.bcd:
    jsr load_vx
    sta tmp0
    ldx 0x00
    lda tmp0
.hund:
    cmp 100
    bcc .tens_setup
    sec
    sbc 100
    inx
    jmp .hund
.tens_setup:
    sta tmp0
    txa
    sta pix_byte
    lda 0x00
    jsr write_i_off
    ldx 0x00
    lda tmp0
.tens:
    cmp 10
    bcc .ones_setup
    sec
    sbc 10
    inx
    jmp .tens
.ones_setup:
    sta tmp1
    txa
    sta pix_byte
    lda 0x01
    jsr write_i_off
    lda tmp1
    sta pix_byte
    lda 0x02
    jsr write_i_off
    rts

opF_st_mem:
    jmp fx55_impl

opF_ld_mem:
    jmp fx65_impl

; A = offset from I, pix_byte = value
write_i_off:
    sta tmp2
    lda i_lo
    clc
    adc tmp2
    sta tmp0
    lda i_hi
    adc 0x00
    and 0x0F
    clc
    adc CHIP8_BASE_HI
    tad
    lda tmp0
    tae
    ldy 0x00
    ldx 0x00
    lda pix_byte
    sta yde,x
    rts

fx55_impl:
    lda 0x00
    sta tmp3
.fx55_loop:
    ldx tmp3
    lda vregs,x
    sta pix_byte
    lda i_lo
    clc
    adc tmp3
    sta tmp0
    lda i_hi
    adc 0x00
    and 0x0F
    clc
    adc CHIP8_BASE_HI
    tad
    lda tmp0
    tae
    ldy 0x00
    ldx 0x00
    lda pix_byte
    sta yde,x
    lda tmp3
    cmp nib_x
    beq .fx55_done
    inc tmp3
    jmp .fx55_loop
.fx55_done:
    rts

fx65_impl:
    lda 0x00
    sta tmp3
.fx65_loop:
    lda i_lo
    clc
    adc tmp3
    sta tmp0
    lda i_hi
    adc 0x00
    and 0x0F
    clc
    adc CHIP8_BASE_HI
    tad
    lda tmp0
    tae
    ldy 0x00
    ldx 0x00
    lda yde,x
    ldx tmp3
    sta vregs,x
    lda tmp3
    cmp nib_x
    beq .fx65_done
    inc tmp3
    jmp .fx65_loop
.fx65_done:
    rts

skip_next:
    lda pc_lo
    clc
    adc 0x02
    sta pc_lo
    lda pc_hi
    adc 0x00
    and 0x0F
    sta pc_hi
    rts

; =====================================================
; FX0A completion: first pressed key → V[wait_reg]
; =====================================================
try_finish_wait_key:
    ldx 0x00
.scan:
    lda keys,x
    bne .got
    inx
    cpx 0x10
    bne .scan
    rts
.got:
    txa
    ldx wait_reg
    sta vregs,x
    lda 0x00
    sta waiting_key
    rts

; =====================================================
; Input
; =====================================================
poll_input:
    lda link_mode
    bne poll_input_link
    ; One char per frame so scripted input is not drained in a burst
    lda ACIA_CONTROL_STATUS_ADDR
    bit ACIA_STATUS_REG_RECEIVE_DATA_REGISTER_FULL
    beq .done
    lda ACIA_RW_DATA_ADDR
    jsr handle_key
.done:
    rts

; Link path: consume INPUT.KEY_ASCII (ignore other frames / key-ups).
poll_input_link:
.pil_next:
    jsr otto_link_poll
    bcc .pil_done
    lda OL_CH
    cmp OL_CH_INPUT
    bne .pil_next
    lda OL_CMD
    cmp OL_INPUT_KEY_ASCII
    bne .pil_next
    lda OL_LEN
    cmp 0x02
    bcc .pil_next
    lda OL_PAYLOAD + 1          ; down flag
    beq .pil_next               ; ignore releases (edge-latched keys)
    lda OL_PAYLOAD              ; ascii
    jsr handle_key
.pil_done:
    rts

handle_key:
    ; ESC only quits in-game (Q is CHIP-8 key 4)
    cmp 0x1B
    beq .quit
    cmp "p"
    beq .pause
    cmp "P"
    beq .pause

    jsr map_key_to_hex
    bcs .not_pad
    tax
    lda 0x01
    sta keys,x
.not_pad:
    rts
.quit:
    lda 0x01
    sta quit_emu
    rts
.pause:
    lda paused
    eor 0x01
    sta paused
    rts

; A=char → A=hex 0..F, C=0 if mapped; C=1 if not
; Layout:  1 2 3 4     → 1 2 3 C
;          Q W E R     → 4 5 6 D
;          A S D F     → 7 8 9 E
;          Z X C V     → A 0 B F
; Digits 0-9 also map to 0-9; Y/U/I/O/G/H/J/K as alt hex A-F helpers.
map_key_to_hex:
    cmp "1"
    beq .h1
    cmp "2"
    beq .h2
    cmp "3"
    beq .h3
    cmp "4"
    beq .hc
    cmp "q"
    beq .h4
    cmp "Q"
    beq .h4
    cmp "w"
    beq .h5
    cmp "W"
    beq .h5
    cmp "e"
    beq .h6
    cmp "E"
    beq .h6
    cmp "r"
    beq .hd
    cmp "R"
    beq .hd
    cmp "a"
    beq .h7
    cmp "A"
    beq .h7
    cmp "s"
    beq .h8
    cmp "S"
    beq .h8
    cmp "d"
    beq .h9
    cmp "D"
    beq .h9
    cmp "f"
    beq .he
    cmp "F"
    beq .he
    cmp "z"
    beq .ha
    cmp "Z"
    beq .ha
    cmp "x"
    beq .h0
    cmp "X"
    beq .h0
    cmp "c"
    beq .hb
    cmp "C"
    beq .hb
    cmp "v"
    beq .hf
    cmp "V"
    beq .hf
    cmp "0"
    beq .h0
    cmp "5"
    beq .h5
    cmp "6"
    beq .h6
    cmp "7"
    beq .h7
    cmp "8"
    beq .h8
    cmp "9"
    beq .h9
    cmp "y"
    beq .ha
    cmp "Y"
    beq .ha
    cmp "u"
    beq .hb
    cmp "U"
    beq .hb
    cmp "i"
    beq .hc
    cmp "I"
    beq .hc
    cmp "o"
    beq .hd
    cmp "O"
    beq .hd
    cmp "g"
    beq .he
    cmp "G"
    beq .he
    cmp "h"
    beq .hf
    cmp "H"
    beq .hf
    sec
    rts
.h0: lda 0x00
    clc
    rts
.h1: lda 0x01
    clc
    rts
.h2: lda 0x02
    clc
    rts
.h3: lda 0x03
    clc
    rts
.h4: lda 0x04
    clc
    rts
.h5: lda 0x05
    clc
    rts
.h6: lda 0x06
    clc
    rts
.h7: lda 0x07
    clc
    rts
.h8: lda 0x08
    clc
    rts
.h9: lda 0x09
    clc
    rts
.ha: lda 0x0A
    clc
    rts
.hb: lda 0x0B
    clc
    rts
.hc: lda 0x0C
    clc
    rts
.hd: lda 0x0D
    clc
    rts
.he: lda 0x0E
    clc
    rts
.hf: lda 0x0F
    clc
    rts

; =====================================================
; VT100 display
; =====================================================
draw_static_frame:
    jsr VT100_ERASE_SCREEN
    jsr VT100_TEXT_RESET
    ldd 1
    lde 2
    jsr VT100_CURSOR_POSITION
    jsr VT100_FG_CYAN
    jsr VT100_TEXT_BOLD
    ldd banner[15:8]
    lde banner[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET
    ldd 35
    lde 2
    jsr VT100_CURSOR_POSITION
    ldd help_line[15:8]
    lde help_line[7:0]
    jsr ACIA_SEND_STRING
    rts

redraw_all:
    ldx 0x00
    lda 0x01
.ra:
    sta dirty,x
    inx
    cpx DISP_H
    bne .ra
    jmp redraw_dirty

redraw_dirty:
    lda link_mode
    bne redraw_dirty_link
    lda 0x00
    sta row_y
.rd_row:
    ldx row_y
    lda dirty,x
    beq .rd_next
    jsr draw_row
    ldx row_y
    lda 0x00
    sta dirty,x
.rd_next:
    inc row_y
    lda row_y
    cmp DISP_H
    bne .rd_row
    jsr VT100_TEXT_RESET
    rts

; --- Otto Link DISP path (64×32 → FB via DISP.FB rows) ---
try_link_session:
    lda 0x00
    sta link_mode
    jsr otto_link_enter
    bcc .tls_recover
    lda 0x01
    sta link_mode
    lda 0x01
    jsr otto_link_disp_mode
    lda 0x00
    jsr otto_link_disp_clear
    rts
.tls_recover:
    ; CSI may have switched VGA32 to Link even if we missed HELLO — force EXIT.
    jsr otto_link_exit
    lda 0x00
    sta link_mode
    rts

end_link_session:
    lda link_mode
    beq .els_done
    jsr otto_link_exit
    lda 0x00
    sta link_mode
.els_done:
    rts

redraw_dirty_link:
    lda 0x00
    sta row_y
.rdl_row:
    ldx row_y
    lda dirty,x
    beq .rdl_next
    jsr draw_row_link
    ldx row_y
    lda 0x00
    sta dirty,x
.rdl_next:
    inc row_y
    lda row_y
    cmp DISP_H
    bne .rdl_row
    rts

; CHIP-8 row → DISP.FB at 4× scale (256×4 strip, centered: y = 32 + row*4).
; w=256 does not fit u8, so each scanline is two frames (x=0/128, w=128).
draw_row_link:
    lda row_y
    asl a
    asl a
    clc
    adc 0x20
    sta draw_y                  ; canvas y base
    lda 0x00
    sta sprite_row              ; 0..3 vertical repeats
.drl_strip:
    jsr draw_row_link_pack      ; OL_PAYLOAD+4 = 64 bytes (256 px)

    ; left: x=0, w=128, pixels[0..31]
    lda 0x00
    sta OL_PAYLOAD
    lda draw_y
    clc
    adc sprite_row
    sta OL_PAYLOAD + 1
    lda 0x80
    sta OL_PAYLOAD + 2
    lda 0x01
    sta OL_PAYLOAD + 3
    lda 0x24                    ; 4 + 32
    sta OL_LEN
    lda OL_CH_DISP
    sta OL_CH
    lda OL_DISP_FB
    sta OL_CMD
    jsr otto_link_tx

    ; right: x=128, move pixels[32..63] down to +4
    ldx 0x00
.drl_rcopy:
    lda OL_PAYLOAD + 36,x       ; +4 + 32
    sta OL_PAYLOAD + 4,x
    inx
    cpx 0x20
    bne .drl_rcopy
    lda 0x80
    sta OL_PAYLOAD
    lda draw_y
    clc
    adc sprite_row
    sta OL_PAYLOAD + 1
    lda 0x80
    sta OL_PAYLOAD + 2
    lda 0x01
    sta OL_PAYLOAD + 3
    lda 0x24
    sta OL_LEN
    lda OL_CH_DISP
    sta OL_CH
    lda OL_DISP_FB
    sta OL_CMD
    jsr otto_link_tx

    inc sprite_row
    lda sprite_row
    cmp 0x04
    bne .drl_strip
    rts

; Pack CHIP-8 row_y → OL_PAYLOAD+4 (64 bytes). Each pixel → 4× colour 0/3.
draw_row_link_pack:
    lda row_y
    asl a
    asl a
    asl a
    sta byte_i
    lda 0x00
    sta col_x
    sta pack_out
    sta copy_len
.drlp_bytes:
    ldx byte_i
    lda display,x
    sta pix_byte
    lda 0x00
    sta bit_i
.drlp_bits:
    lda pix_byte
    and 0x80
    beq .drlp_off
    lda 0x03
    jmp .drlp_col
.drlp_off:
    lda 0x00
.drlp_col:
    sta pix_mask
    lda 0x04
    sta tmp0
.drlp_hrep:
    lda pack_out
    asl a
    asl a
    ora pix_mask
    sta pack_out
    inc copy_len
    lda copy_len
    cmp 0x04
    bne .drlp_hnxt
    ldx col_x
    lda pack_out
    sta OL_PAYLOAD + 4,x
    inx
    stx col_x
    lda 0x00
    sta pack_out
    sta copy_len
.drlp_hnxt:
    dec tmp0
    bne .drlp_hrep
    lda pix_byte
    asl a
    sta pix_byte
    inc bit_i
    lda bit_i
    cmp 0x08
    bne .drlp_bits
    inc byte_i
    lda col_x
    cmp 0x40
    bcc .drlp_bytes
    rts

; Draw display row row_y (64 chars) — VT100
draw_row:
    lda row_y
    clc
    adc SCR_TOP
    tad
    lde SCR_LEFT
    jsr VT100_CURSOR_POSITION
    ; byte base = row_y * 8
    lda row_y
    asl a
    asl a
    asl a
    sta byte_i
    lda 0x00
    sta col_x
.dr_bytes:
    ldx byte_i
    lda display,x
    sta pix_byte
    lda 0x00
    sta bit_i
.dr_bits:
    lda pix_byte
    and 0x80
    beq .dot
    jsr VT100_BG_GREEN
    lda " "
    jsr ACIA_SEND_CHAR
    jsr VT100_TEXT_RESET
    jmp .adv
.dot:
    lda "."
    jsr ACIA_SEND_CHAR
.adv:
    lda pix_byte
    asl a
    sta pix_byte
    inc bit_i
    lda bit_i
    cmp 0x08
    bne .dr_bits
    inc byte_i
    inc col_x
    lda col_x
    cmp 0x08
    bne .dr_bytes
    rts

hide_cursor:
    lda 0x1B
    jsr ACIA_SEND_CHAR
    lda "["
    jsr ACIA_SEND_CHAR
    lda "?"
    jsr ACIA_SEND_CHAR
    lda "2"
    jsr ACIA_SEND_CHAR
    lda "5"
    jsr ACIA_SEND_CHAR
    lda "l"
    jmp ACIA_SEND_CHAR

show_cursor:
    lda 0x1B
    jsr ACIA_SEND_CHAR
    lda "["
    jsr ACIA_SEND_CHAR
    lda "?"
    jsr ACIA_SEND_CHAR
    lda "2"
    jsr ACIA_SEND_CHAR
    lda "5"
    jsr ACIA_SEND_CHAR
    lda "h"
    jmp ACIA_SEND_CHAR

short_delay:
    ldx 0x20
.d1:
    ldy 0xFF
.d2:
    dey
    bne .d2
    dex
    bne .d1
    rts

clear_keys:
    ldx 0x00
    lda 0x00
.ck:
    sta keys,x
    inx
    cpx 0x10
    bne .ck
    rts

; =====================================================
; Data: font, ROMs, strings
; =====================================================
font_data:
    #d 0xF0, 0x90, 0x90, 0x90, 0xF0 ; 0
    #d 0x20, 0x60, 0x20, 0x20, 0x70 ; 1
    #d 0xF0, 0x10, 0xF0, 0x80, 0xF0 ; 2
    #d 0xF0, 0x10, 0xF0, 0x10, 0xF0 ; 3
    #d 0x90, 0x90, 0xF0, 0x10, 0x10 ; 4
    #d 0xF0, 0x80, 0xF0, 0x10, 0xF0 ; 5
    #d 0xF0, 0x80, 0xF0, 0x90, 0xF0 ; 6
    #d 0xF0, 0x10, 0x20, 0x40, 0x40 ; 7
    #d 0xF0, 0x90, 0xF0, 0x90, 0xF0 ; 8
    #d 0xF0, 0x90, 0xF0, 0x10, 0xF0 ; 9
    #d 0xF0, 0x90, 0xF0, 0x90, 0x90 ; A
    #d 0xE0, 0x90, 0xE0, 0x90, 0xE0 ; B
    #d 0xF0, 0x80, 0x80, 0x80, 0xF0 ; C
    #d 0xE0, 0x90, 0x90, 0x90, 0xE0 ; D
    #d 0xF0, 0x80, 0xF0, 0x80, 0xF0 ; E
    #d 0xF0, 0x80, 0xF0, 0x80, 0x80 ; F

ibm_rom_len:
    #d 0x84                  ; 132 bytes
ibm_rom:
    #d 0x00, 0xE0, 0xA2, 0x2A, 0x60, 0x0C, 0x61, 0x08
    #d 0xD0, 0x1F, 0x70, 0x09, 0xA2, 0x39, 0xD0, 0x1F
    #d 0xA2, 0x48, 0x70, 0x08, 0xD0, 0x1F, 0x70, 0x04
    #d 0xA2, 0x57, 0xD0, 0x1F, 0x70, 0x08, 0xA2, 0x66
    #d 0xD0, 0x1F, 0x70, 0x08, 0xA2, 0x75, 0xD0, 0x1F
    #d 0x12, 0x28, 0xFF, 0x00, 0xFF, 0x00, 0x3C, 0x00
    #d 0x3C, 0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C, 0x00
    #d 0xFF, 0x00, 0xFF, 0xFF, 0x00, 0xFF, 0x00, 0x38
    #d 0x00, 0x3F, 0x00, 0x3F, 0x00, 0x38, 0x00, 0xFF
    #d 0x00, 0xFF, 0x80, 0x00, 0xE0, 0x00, 0xE0, 0x00
    #d 0x80, 0x00, 0x80, 0x00, 0xE0, 0x00, 0xE0, 0x00
    #d 0x80, 0xFF, 0x00, 0xFF, 0x00, 0x38, 0x00, 0x3F
    #d 0x00, 0x3F, 0x00, 0x38, 0x00, 0xFF, 0x00, 0xFF
    #d 0x00, 0x00, 0x00, 0x00

test_rom_len:
    #d 0x0B                  ; 11 bytes (code + sprite)
test_rom:
    ; 0x200: V0=0, V1=0, I=0x20A, DRW V0,V1,1, then 0000 halt
    #d 0x60, 0x00       ; LD V0, 0
    #d 0x61, 0x00       ; LD V1, 0
    #d 0xA2, 0x0A       ; LD I, 0x20A
    #d 0xD0, 0x11       ; DRW V0, V1, 1
    #d 0x00, 0x00       ; halt
    #d 0xFF             ; sprite row at 0x20A

menu_msg:
    #d "=== OTTO CHIP-8 ===", 0x0A, 0x0D
    #d 0x0A, 0x0D
    #d "1  IBM Logo", 0x0A, 0x0D
    #d "2  Self-test (draw + halt)", 0x0A, 0x0D
    #d "3  Run memory @ 0xD200", 0x0A, 0x0D
    #d "Q  Quit", 0x0A, 0x0D
    #d 0x0A, 0x0D
    #d "Keys: 1234/QWER/ASDF/ZXCV  P=pause  ESC=menu", 0x0A, 0x0D
    #d "> ", 0x00

banner:
    #d "OTTO CHIP-8", 0x00

help_line:
    #d "P pause | ESC menu", 0x00

halt_msg:
    #d "HALTED - key or wait", 0x00

bye_msg:
    #d "Thanks for using Otto CHIP-8!", 0x0A, 0x0D, 0x00

#include "../lib/otto_link/otto_link.asm"
