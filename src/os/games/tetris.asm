; @load-address 0x8400
; =====================================================
; Otto Tetris — VT100 color terminal game
; =====================================================
; Controls:
;   Left/Right  A/D or arrow keys
;   Soft drop   S or Down
;   Rotate      W / Up / Space
;   Hard drop   Enter
;   Pause       P
;   Quit        Q or ESC (alone)
;
; Compatible with kernel ABI v1.2.101+ (no RANDOM_BYTE /
; ACIA_READ_ESCAPE_KEY dependency — local ESC parse + timer RNG).
; =====================================================

#include "../../asm/ruledef.asm"
#include "../../kernel/symbols.asm"

#bankdef ram
{
    #addr 0x8400
    #size 0x6C00
    #outp 0
}

; --- Playfield geometry (VT100 1-based rows/cols) ---
#const BOARD_W = 10
#const BOARD_H = 20
#const BOARD_CELLS = 200
#const BOARD_TOP = 2
#const BOARD_LEFT = 4
#const HUD_COL = 28
#const HUD_ROW = 2

; Piece types 0..6 map to board colors 1..7
#const PIECE_I = 0
#const PIECE_O = 1
#const PIECE_T = 2
#const PIECE_S = 3
#const PIECE_Z = 4
#const PIECE_J = 5
#const PIECE_L = 6

; Gravity uses INT_TIMER_COUNTER (10 Hz). fall_delay = ticks between drops.
#const FALL_DELAY_START = 8
#const FALL_DELAY_MIN = 1
#const LINES_PER_LEVEL = 10

#bank ram

; Jump over page-aligned BSS. Otto STA/LDA zp,X does NOT page-cross
; (see microcode STApx), so the 200-byte board must sit in one page.
    jmp start

; =====================================================
; BSS — board + vars in page 0x8500 (no indexed page-cross)
; =====================================================
#addr 0x8500

board:
    #res BOARD_CELLS

piece_type:     #d 0x00
piece_rot:      #d 0x00
piece_x:        #d 0x00
piece_y:        #d 0x00
next_type:      #d 0x00

test_x:         #d 0x00
test_y:         #d 0x00
test_rot:       #d 0x00
shape0:         #d 0x00
shape1:         #d 0x00
cell_i:         #d 0x00
cx:             #d 0x00
cy:             #d 0x00
cell_color:     #d 0x00
lock_color:     #d 0x00

move_dx:        #d 0x00
move_dy:        #d 0x00

fall_timer:     #d 0x00
fall_delay:     #d 0x00

score_lo:       #d 0x00
score_hi:       #d 0x00
lines_lo:       #d 0x00
lines_hi:       #d 0x00
level:          #d 0x00
lines_cleared:  #d 0x00
scan_y:         #d 0x00
src_y:          #d 0x00

add_lo:         #d 0x00
add_hi:         #d 0x00
mul_cnt:        #d 0x00
tmp_cell:       #d 0x00
tmp_idx:        #d 0x00

rng_state:      #d 0x00
esc_wait:       #d 0x00
game_over:      #d 0x00
paused:         #d 0x00
quit_flag:      #d 0x00
saved_type:     #d 0x00
need_redraw:    #d 0x00
board_dirty:    #d 0x00
last_tick:      #d 0x00
prev_x:         #d 0x00
prev_y:         #d 0x00
prev_rot:       #d 0x00
prev_type:      #d 0x00
prev_valid:     #d 0x00

; =====================================================
; Entry
; =====================================================
#addr 0x8600
start:
    ; Enable timer so INT_TIMER_COUNTER advances (RNG seed / gravity)
    lda INT_TIMER
    tai
    cli

    jsr hide_cursor
    jsr VT100_ERASE_SCREEN
    jsr VT100_CURSOR_HOME
    jsr VT100_TEXT_RESET

    ldd title_msg[15:8]
    lde title_msg[7:0]
    jsr ACIA_SEND_STRING

    jsr ACIA_READ_CHAR          ; wait for any key (also mixes RNG)

    ; Seed RNG from timer + key
    eor INT_TIMER_COUNTER_LSB
    sta rng_state
    lda INT_TIMER_COUNTER_MSB
    eor rng_state
    bne .seed_ok
    lda 0xA5
.seed_ok:
    sta rng_state

new_game:
    jsr clear_board
    lda 0x00
    sta score_lo
    sta score_hi
    sta lines_lo
    sta lines_hi
    sta level
    sta game_over
    sta paused
    lda FALL_DELAY_START
    sta fall_delay
    sta fall_timer
    lda INT_TIMER_COUNTER_LSB
    sta last_tick

    jsr draw_static_ui
    jsr spawn_next_init
    jsr spawn_piece
    bcs game_over_screen        ; should not fail on empty board
    lda 0x00
    sta prev_valid
    lda 0x01
    sta board_dirty
    sta need_redraw
    jsr draw_frame

; =====================================================
; Main loop
; =====================================================
main_loop:
    lda game_over
    bne game_over_screen

    jsr poll_input
    lda quit_flag
    bne quit_game

    lda paused
    bne .paused_frame

    jsr tick_gravity
    lda need_redraw
    beq .frame_delay
    jsr draw_frame
    lda 0x00
    sta need_redraw

.frame_delay:
    jsr short_delay
    jmp main_loop

.paused_frame:
    jsr draw_hud
    jsr short_delay
    jmp main_loop

; =====================================================
; Game over / quit
; =====================================================
game_over_screen:
    lda 0x01
    sta board_dirty
    jsr draw_frame
    ldd 12
    lde 6
    jsr VT100_CURSOR_POSITION
    jsr VT100_BG_RED
    jsr VT100_FG_WHITE
    jsr VT100_TEXT_BOLD
    ldd gameover_msg[15:8]
    lde gameover_msg[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET

    ldd 14
    lde 4
    jsr VT100_CURSOR_POSITION
    ldd again_msg[15:8]
    lde again_msg[7:0]
    jsr ACIA_SEND_STRING

.wait_again:
    jsr ACIA_READ_CHAR
    cmp "n"
    beq quit_game
    cmp "N"
    beq quit_game
    cmp "q"
    beq quit_game
    cmp "Q"
    beq quit_game
    cmp "y"
    beq .restart
    cmp "Y"
    beq .restart
    cmp 0x0D
    beq .restart
    jmp .wait_again

.restart:
    lda 0x00
    sta quit_flag
    jmp new_game

quit_game:
    jsr VT100_TEXT_RESET
    jsr show_cursor
    jsr VT100_ERASE_SCREEN
    jsr VT100_CURSOR_HOME
    ldd bye_msg[15:8]
    lde bye_msg[7:0]
    jsr ACIA_SEND_STRING
    rts

; =====================================================
; Gravity
; =====================================================
tick_gravity:
    ; Wait until INT_TIMER_COUNTER_LSB changes (10 Hz tick)
    lda INT_TIMER_COUNTER_LSB
    cmp last_tick
    beq .done
    sta last_tick
    dec fall_timer
    bne .done
    lda fall_delay
    sta fall_timer
    jsr try_move_down
    bcs .locked
    lda 0x01
    sta need_redraw
.done:
    rts
.locked:
    jsr lock_piece
    jsr clear_lines
    jsr spawn_piece
    bcc .spawn_ok
    lda 0x01
    sta game_over
.spawn_ok:
    lda 0x01
    sta board_dirty
    sta need_redraw
    rts

; =====================================================
; Input (non-blocking poll of ACIA #1)
; =====================================================
poll_input:
.poll_more:
    lda ACIA_CONTROL_STATUS_ADDR
    bit ACIA_STATUS_REG_RECEIVE_DATA_REGISTER_FULL
    beq .no_char
    lda ACIA_RW_DATA_ADDR
    jsr handle_key
    jmp .poll_more
.no_char:
    rts

; A = key
handle_key:
    cmp 0x1B
    bne .not_esc
    jmp handle_escape

.not_esc:
    cmp "q"
    beq .quit
    cmp "Q"
    beq .quit
    cmp "p"
    beq .pause
    cmp "P"
    beq .pause

    ; Ignore gameplay keys while paused / game over
    pha
    lda paused
    ora game_over
    beq .playable
    pla
    rts
.playable:
    pla

    cmp "a"
    beq .left
    cmp "A"
    beq .left
    cmp "d"
    beq .right
    cmp "D"
    beq .right
    cmp "s"
    beq .soft
    cmp "S"
    beq .soft
    cmp "w"
    beq .rot
    cmp "W"
    beq .rot
    cmp " "
    beq .rot
    cmp 0x0D
    beq .hard
    rts

.quit:
    lda 0x01
    sta quit_flag
    rts

.pause:
    lda paused
    eor 0x01
    sta paused
    rts

.left:
    jmp do_left
.right:
    jmp do_right
.soft:
    jmp do_soft
.rot:
    jmp do_rotate
.hard:
    jmp hard_drop

do_left:
    lda 0xFF                ; dx = -1
    sta move_dx
    lda 0x00
    sta move_dy
    jsr try_move
    bcc .left_moved
    rts
.left_moved:
    lda 0x01
    sta need_redraw
    rts

do_right:
    lda 0x01
    sta move_dx
    lda 0x00
    sta move_dy
    jsr try_move
    bcc .right_moved
    rts
.right_moved:
    lda 0x01
    sta need_redraw
    rts

do_soft:
    jsr try_move_down
    bcs .soft_blocked
    jsr score_add_1
    lda 0x01
    sta need_redraw
    lda 0x01
    sta fall_timer
.soft_blocked:
    rts

do_rotate:
    jsr try_rotate
    bcs .rot_fail
    lda 0x01
    sta need_redraw
.rot_fail:
    rts

; ESC already consumed. Parse CSI arrows or bare ESC = quit.
handle_escape:
    ; Brief wait for '[' — if nothing, treat as quit
    jsr wait_escape_byte
    bcc .esc_quit
    cmp "["
    beq .csi
    cmp "O"
    beq .ss3
.esc_quit:
    lda 0x01
    sta quit_flag
    rts

.ss3:
    jsr wait_escape_byte
    bcc .esc_quit
    jmp .arrow_final

.csi:
    jsr wait_escape_byte
    bcc .esc_quit
.arrow_final:
    ; Ignore if paused/over
    pha
    lda paused
    ora game_over
    beq .arrow_ok
    pla
    rts
.arrow_ok:
    pla
    cmp "D"                 ; left
    beq do_left
    cmp "C"                 ; right
    beq do_right
    cmp "B"                 ; down
    beq do_soft
    cmp "A"                 ; up = rotate
    beq do_rotate
    rts

; Wait briefly for next ESC-sequence byte. C=1 and A=byte if got one.
wait_escape_byte:
    lda 0x40
    sta esc_wait
.wait_loop:
    lda ACIA_CONTROL_STATUS_ADDR
    bit ACIA_STATUS_REG_RECEIVE_DATA_REGISTER_FULL
    bne .got
    dec esc_wait
    bne .wait_loop
    ; longer spin
    ldx 0x80
.spin_x:
    ldy 0xFF
.spin_y:
    dey
    bne .spin_y
    dex
    bne .spin_x
    lda ACIA_CONTROL_STATUS_ADDR
    bit ACIA_STATUS_REG_RECEIVE_DATA_REGISTER_FULL
    bne .got
    clc
    rts
.got:
    lda ACIA_RW_DATA_ADDR
    sec
    rts

; =====================================================
; Piece spawn / next
; =====================================================
spawn_next_init:
    jsr random_piece
    sta next_type
    rts

spawn_piece:
    ; current = next; roll new next
    lda next_type
    sta piece_type
    jsr random_piece
    sta next_type

    lda 0x00
    sta piece_rot
    lda 0x03                ; spawn x ~ center of 10-wide
    sta piece_x
    lda 0x00
    sta piece_y

    jsr piece_fits
    bcc .ok
    sec                     ; game over
    rts
.ok:
    clc
    rts

; =====================================================
; Movement / rotation / drop
; =====================================================
try_move_down:
    lda 0x00
    sta move_dx
    lda 0x01
    sta move_dy
    jsr try_move
    rts

; Applies move_dx/move_dy if fits. C=0 ok, C=1 blocked.
try_move:
    lda piece_x
    clc
    adc move_dx
    sta test_x
    lda piece_y
    clc
    adc move_dy
    sta test_y
    lda piece_rot
    sta test_rot
    jsr fits_at_test
    bcs .blocked
    lda test_x
    sta piece_x
    lda test_y
    sta piece_y
    clc
    rts
.blocked:
    sec
    rts

try_rotate:
    lda piece_rot
    clc
    adc 0x01
    and 0x03
    sta test_rot
    lda piece_y
    sta test_y
    jsr rot_try_offsets
    bcc .rot_ok
    ; Floor kicks: CCW masks can sit one row lower in the 4×4 box.
    lda test_y
    beq .rot_fail
    dec test_y
    jsr rot_try_offsets
    bcc .rot_ok
    lda test_y
    beq .rot_fail
    dec test_y
    jsr rot_try_offsets
    bcc .rot_ok
.rot_fail:
    sec
    rts
.rot_ok:
    lda test_x
    sta piece_x
    lda test_y
    sta piece_y
    lda test_rot
    sta piece_rot
    clc
    rts

; Try test_rot/test_y at piece_x and wall kicks x-1,+1,-2,+2.
; C=0 if any placement fits (test_x holds the successful x).
rot_try_offsets:
    lda piece_x
    sta test_x
    jsr fits_at_test
    bcc .ok
    lda piece_x
    sec
    sbc 0x01
    sta test_x
    jsr fits_at_test
    bcc .ok
    lda piece_x
    clc
    adc 0x01
    sta test_x
    jsr fits_at_test
    bcc .ok
    lda piece_x
    sec
    sbc 0x02
    sta test_x
    jsr fits_at_test
    bcc .ok
    lda piece_x
    clc
    adc 0x02
    sta test_x
    jsr fits_at_test
    bcc .ok
    sec
    rts
.ok:
    clc
    rts

hard_drop:
.hd_loop:
    jsr try_move_down
    bcs .hd_lock
    jsr score_add_2
    jmp .hd_loop
.hd_lock:
    jsr lock_piece
    jsr clear_lines
    jsr spawn_piece
    bcc .hd_ok
    lda 0x01
    sta game_over
.hd_ok:
    lda fall_delay
    sta fall_timer
    lda 0x01
    sta board_dirty
    sta need_redraw
    rts

; =====================================================
; Collision: piece_fits uses current piece_*; fits_at_test uses test_*
; C=0 fits, C=1 collision
; =====================================================
piece_fits:
    lda piece_x
    sta test_x
    lda piece_y
    sta test_y
    lda piece_rot
    sta test_rot
    jmp fits_at_test

fits_at_test:
    jsr get_shape_ptr       ; DE -> 2-byte mask for piece_type/test_rot
    ; Load mask into shape0/shape1
    ldx 0x00
    lda de,x
    sta shape0
    inx
    lda de,x
    sta shape1

    lda 0x00
    sta cell_i              ; 0..15
.fit_loop:
    jsr cell_bit_set        ; Z=1 if empty bit
    beq .fit_next

    ; col = cell_i & 3, row = cell_i >> 2
    lda cell_i
    and 0x03
    clc
    adc test_x
    sta cx
    ; bounds X
    cmp BOARD_W
    bcs .fit_fail           ; unsigned: >=10 or (if negative as >=128)
    ; if test_x was negative and adc wrapped, cx >= 128
    ; also reject if cx underflows: handled by >=BOARD_W for wrap? 
    ; negative test_x: e.g. -1 + 0 = 0xFF >= 10 → fail. Good.

    lda cell_i
    lsr a
    lsr a
    clc
    adc test_y
    sta cy
    cmp BOARD_H
    bcs .fit_fail

    ; board[cy*10+cx] == 0?
    jsr board_index         ; X = index from cy,cx
    lda board,x
    bne .fit_fail

.fit_next:
    inc cell_i
    lda cell_i
    cmp 0x10
    bne .fit_loop
    clc
    rts
.fit_fail:
    sec
    rts

; Z=1 if bit clear for cell_i in shape0/shape1
cell_bit_set:
    lda cell_i
    cmp 0x08
    bcs .hi
    ; bits 0..7 in shape0: cell 0 = bit7, cell 7 = bit0
    tax
    lda shape0
    sta tmp_cell
    jmp .do_and
.hi:
    sec
    sbc 0x08
    tax
    lda shape1
    sta tmp_cell
.do_and:
    ldd cell_masks[15:8]
    lde cell_masks[7:0]
    lda de,x
    and tmp_cell
    rts

; =====================================================
; Lock piece into board
; =====================================================
lock_piece:
    lda piece_x
    sta test_x
    lda piece_y
    sta test_y
    lda piece_rot
    sta test_rot
    jsr get_shape_ptr
    ldx 0x00
    lda de,x
    sta shape0
    inx
    lda de,x
    sta shape1

    lda piece_type
    clc
    adc 0x01                ; color 1..7
    sta lock_color

    lda 0x00
    sta cell_i
.lock_loop:
    jsr cell_bit_set
    beq .lock_next
    lda cell_i
    and 0x03
    clc
    adc test_x
    sta cx
    lda cell_i
    lsr a
    lsr a
    clc
    adc test_y
    sta cy
    jsr board_index
    lda lock_color
    sta board,x
.lock_next:
    inc cell_i
    lda cell_i
    cmp 0x10
    bne .lock_loop
    rts

; =====================================================
; Line clear
; =====================================================
clear_lines:
    lda 0x00
    sta lines_cleared
    lda BOARD_H
    sta scan_y
.scan:
    dec scan_y
    ; check y >= 0 via sign? scan_y starts 20, after dec 19..0 then 0xFF
    lda scan_y
    cmp 0xFF
    beq .scan_done

    jsr row_full            ; Z=1 if full
    bne .scan               ; not full

    ; full → shift down
    inc lines_cleared
    jsr collapse_row        ; remove scan_y, shift above down
    ; re-check same scan_y (now has row from above)
    inc scan_y
    jmp .scan

.scan_done:
    lda lines_cleared
    beq .no_lines
    jsr apply_line_score
    jsr update_level
.no_lines:
    rts

; Z=1 if row scan_y is completely filled
row_full:
    lda scan_y
    sta cy
    lda 0x00
    sta cx
.rf_loop:
    jsr board_index
    lda board,x
    beq .rf_no
    inc cx
    lda cx
    cmp BOARD_W
    bne .rf_loop
    lda 0x00                ; Z=1 full
    rts
.rf_no:
    lda 0x01                ; Z=0 not full
    rts

; Remove row scan_y by copying scan_y-1..0 down one, clear row 0
; NOTE: must not keep cell values in tmp_cell across board_index (it uses
; tmp_cell as scratch). Use lock_color as the copy holding register instead.
collapse_row:
    lda scan_y
    sta cy
.col_loop:
    lda cy
    beq .col_clear_top
    ; copy row cy-1 → row cy
    tax
    dex
    stx src_y
    lda 0x00
    sta cx
.copy_cells:
    ; read from src_y, cx
    lda src_y
    sta cy
    jsr board_index
    lda board,x
    sta lock_color
    ; write to scan destination = src_y+1
    lda src_y
    clc
    adc 0x01
    sta cy
    jsr board_index
    lda lock_color
    sta board,x
    inc cx
    lda cx
    cmp BOARD_W
    bne .copy_cells
    lda src_y
    sta cy
    jmp .col_loop

.col_clear_top:
    lda 0x00
    sta cx
    sta cy
.clr_top:
    jsr board_index
    lda 0x00
    sta board,x
    inc cx
    lda cx
    cmp BOARD_W
    bne .clr_top
    rts

apply_line_score:
    ; Classic-ish: 1=40, 2=100, 3=300, 4=1200  (then × (level+1))
    lda lines_cleared
    cmp 0x01
    beq .s1
    cmp 0x02
    beq .s2
    cmp 0x03
    beq .s3
    ; 4+
    lda 0xB0                ; 1200 = 0x04B0
    sta add_lo
    lda 0x04
    sta add_hi
    jmp .mul_level
.s1:
    lda 40
    sta add_lo
    lda 0x00
    sta add_hi
    jmp .mul_level
.s2:
    lda 100
    sta add_lo
    lda 0x00
    sta add_hi
    jmp .mul_level
.s3:
    lda 0x2C                ; 300 = 0x012C
    sta add_lo
    lda 0x01
    sta add_hi
.mul_level:
    lda level
    clc
    adc 0x01
    sta mul_cnt
.mul_loop:
    lda add_lo
    clc
    adc score_lo
    sta score_lo
    lda add_hi
    adc score_hi
    sta score_hi
    dec mul_cnt
    bne .mul_loop

    ; add to lines counter
    lda lines_lo
    clc
    adc lines_cleared
    sta lines_lo
    lda lines_hi
    adc 0x00
    sta lines_hi
    rts

update_level:
    ; level = lines_lo / 10 (8-bit). Cap level so (level+1)*10 never
    ; overflows the 8-bit threshold scratch used below.
.ul_check:
    lda level
    cmp 20                  ; soft cap; delay already at minimum by then
    bcs .ul_done
    clc
    adc 0x01
    sta tmp_cell            ; level+1
    lda 0x00
    sta mul_cnt
    ldx tmp_cell
.ul_mul:
    clc
    lda mul_cnt
    adc LINES_PER_LEVEL
    sta mul_cnt
    dex
    bne .ul_mul
    lda lines_lo
    cmp mul_cnt
    bcc .ul_done
    inc level
    lda fall_delay
    cmp FALL_DELAY_MIN
    beq .ul_check
    bcc .ul_check
    dec fall_delay
    jmp .ul_check
.ul_done:
    rts

score_add_1:
    inc score_lo
    bne .sa1
    inc score_hi
.sa1:
    rts

score_add_2:
    lda score_lo
    clc
    adc 0x02
    sta score_lo
    lda score_hi
    adc 0x00
    sta score_hi
    rts

; =====================================================
; Board helpers
; cy, cx → X = cy*10+cx  (cy<20, cx<10)
; Clobbers: A, X, tmp_idx. Preserves tmp_cell / lock_color.
; =====================================================
board_index:
    ldx cy
    lda 0x00
    sta tmp_idx
    ; tmp_idx = cy * 10
    cpx 0x00
    beq .bi_add
.bi_mul:
    clc
    lda tmp_idx
    adc BOARD_W
    sta tmp_idx
    dex
    bne .bi_mul
.bi_add:
    lda tmp_idx
    clc
    adc cx
    tax
    rts

clear_board:
    ldx 0x00
    lda 0x00
.cb_loop:
    sta board,x
    inx
    cpx BOARD_CELLS
    bne .cb_loop
    ; clear remaining if BOARD_CELLS=200 — X wraps after 256; do 200 only
    ; 200 = 0xC8, cpx works
    rts

; =====================================================
; Shape pointer: DE = pieces + (type*8 + rot*2)
; =====================================================
get_shape_ptr:
    lda piece_type
    asl a
    asl a
    asl a                   ; *8
    sta tmp_idx
    lda test_rot
    asl a                   ; *2
    clc
    adc tmp_idx
    tay                     ; offset 0..55
    ldd pieces[15:8]
    lde pieces[7:0]
    ; DE += Y
    tya
    clc
    adc e
    tae
    tda
    adc 0x00
    tad
    rts

; =====================================================
; RNG: 0..6  (LFSR + timer mix, reject 7)
; =====================================================
random_piece:
.rp_retry:
    lda rng_state
    beq .rp_reseed
    asl a
    bcc .rp_no_eor
    eor 0x1D
.rp_no_eor:
    eor INT_TIMER_COUNTER_LSB
    sta rng_state
    and 0x07
    cmp 0x07
    beq .rp_retry
    rts
.rp_reseed:
    lda INT_TIMER_COUNTER_LSB
    eor INT_TIMER_COUNTER_MSB
    eor 0xA5
    sta rng_state
    jmp .rp_retry

; =====================================================
; Drawing
; =====================================================
; Full board redraw only when board_dirty (lock / line clear / start).
; Otherwise erase the previous piece cells and paint the new one — avoids
; the serial flicker of rewriting all 200 cells every gravity tick.
draw_frame:
    lda board_dirty
    beq .piece_only
    jsr draw_board
    lda 0x00
    sta board_dirty
    sta prev_valid          ; board already shows emptied cells
    jsr draw_piece
    jsr save_prev_piece
    jsr draw_hud
    jsr draw_next
    rts
.piece_only:
    jsr erase_prev_piece
    jsr draw_piece
    jsr save_prev_piece
    jsr draw_hud
    rts

save_prev_piece:
    lda piece_x
    sta prev_x
    lda piece_y
    sta prev_y
    lda piece_rot
    sta prev_rot
    lda piece_type
    sta prev_type
    lda 0x01
    sta prev_valid
    rts

; Redraw board cells under the previous piece location
erase_prev_piece:
    lda prev_valid
    bne .ep_go
    rts
.ep_go:
    lda piece_type
    pha
    lda prev_x
    sta test_x
    lda prev_y
    sta test_y
    lda prev_rot
    sta test_rot
    lda prev_type
    sta piece_type
    jsr get_shape_ptr
    ldx 0x00
    lda de,x
    sta shape0
    inx
    lda de,x
    sta shape1

    lda 0x00
    sta cell_i
.ep_loop:
    jsr cell_bit_set
    beq .ep_next
    lda cell_i
    and 0x03
    clc
    adc test_x
    sta cx
    lda cell_i
    lsr a
    lsr a
    clc
    adc test_y
    sta cy
    lda cy
    cmp BOARD_H
    bcs .ep_next
    lda cx
    cmp BOARD_W
    bcs .ep_next
    jsr board_index
    lda board,x
    sta cell_color
    jsr draw_cell_at_cxcy
.ep_next:
    inc cell_i
    lda cell_i
    cmp 0x10
    bne .ep_loop
    pla
    sta piece_type
    jsr VT100_TEXT_RESET
    rts

draw_static_ui:
    jsr VT100_ERASE_SCREEN
    jsr VT100_TEXT_RESET
    ; Title
    ldd 1
    lde 4
    jsr VT100_CURSOR_POSITION
    jsr VT100_FG_CYAN
    jsr VT100_TEXT_BOLD
    ldd banner[15:8]
    lde banner[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET

    ; Top border
    ldd BOARD_TOP
    ; row BOARD_TOP-1 for border
    lda BOARD_TOP
    sec
    sbc 0x01
    tad
    lde BOARD_LEFT
    dee                     ; col-1
    jsr VT100_CURSOR_POSITION
    lda "+"
    jsr ACIA_SEND_CHAR
    ldx BOARD_W
.top_bar:
    lda "-"
    jsr ACIA_SEND_CHAR
    lda "-"
    jsr ACIA_SEND_CHAR
    dex
    bne .top_bar
    lda "+"
    jsr ACIA_SEND_CHAR

    ; Side borders for each row
    lda 0x00
    sta cy
.side_loop:
    ; left
    lda cy
    clc
    adc BOARD_TOP
    tad
    lda BOARD_LEFT
    sec
    sbc 0x01
    tae
    jsr VT100_CURSOR_POSITION
    lda "|"
    jsr ACIA_SEND_CHAR
    ; right
    lda cy
    clc
    adc BOARD_TOP
    tad
    lda BOARD_LEFT
    clc
    adc 20                  ; 10 cells * 2
    tae
    jsr VT100_CURSOR_POSITION
    lda "|"
    jsr ACIA_SEND_CHAR
    inc cy
    lda cy
    cmp BOARD_H
    bne .side_loop

    ; Bottom border
    lda BOARD_TOP
    clc
    adc BOARD_H
    tad
    lda BOARD_LEFT
    sec
    sbc 0x01
    tae
    jsr VT100_CURSOR_POSITION
    lda "+"
    jsr ACIA_SEND_CHAR
    ldx BOARD_W
.bot_bar:
    lda "-"
    jsr ACIA_SEND_CHAR
    lda "-"
    jsr ACIA_SEND_CHAR
    dex
    bne .bot_bar
    lda "+"
    jsr ACIA_SEND_CHAR

    ; Help text
    ldd 23
    lde 2
    jsr VT100_CURSOR_POSITION
    ldd help_msg[15:8]
    lde help_msg[7:0]
    jsr ACIA_SEND_STRING
    rts

draw_board:
    lda 0x00
    sta cy
.db_row:
    ; One cursor position per row; cells advance the cursor
    lda cy
    clc
    adc BOARD_TOP
    tad
    lde BOARD_LEFT
    jsr VT100_CURSOR_POSITION
    lda 0x00
    sta cx
.db_col:
    jsr board_index
    lda board,x
    sta cell_color
    jsr draw_cell_here
    inc cx
    lda cx
    cmp BOARD_W
    bne .db_col
    inc cy
    lda cy
    cmp BOARD_H
    bne .db_row
    jsr VT100_TEXT_RESET
    rts

; Draw active piece over board
draw_piece:
    lda piece_x
    sta test_x
    lda piece_y
    sta test_y
    lda piece_rot
    sta test_rot
    jsr get_shape_ptr
    ldx 0x00
    lda de,x
    sta shape0
    inx
    lda de,x
    sta shape1
    lda piece_type
    clc
    adc 0x01
    sta cell_color

    lda 0x00
    sta cell_i
.dp_loop:
    jsr cell_bit_set
    beq .dp_next
    lda cell_i
    and 0x03
    clc
    adc test_x
    sta cx
    lda cell_i
    lsr a
    lsr a
    clc
    adc test_y
    sta cy
    ; skip if off top (shouldn't for active) or invalid
    lda cy
    cmp BOARD_H
    bcs .dp_next
    lda cx
    cmp BOARD_W
    bcs .dp_next
    jsr draw_cell_at_cxcy
.dp_next:
    inc cell_i
    lda cell_i
    cmp 0x10
    bne .dp_loop
    jsr VT100_TEXT_RESET
    rts

; cell_color, cx, cy → VT100 cell with cursor move
draw_cell_at_cxcy:
    lda cy
    clc
    adc BOARD_TOP
    tad
    lda cx
    asl a                   ; *2
    clc
    adc BOARD_LEFT
    tae
    jsr VT100_CURSOR_POSITION
    jmp draw_cell_here

; Emit one cell at the current cursor (2 cols)
draw_cell_here:
    lda cell_color
    beq .empty_cell
    jsr set_bg_color
    lda " "
    jsr ACIA_SEND_CHAR
    lda " "
    jsr ACIA_SEND_CHAR
    jsr VT100_TEXT_RESET
    rts
.empty_cell:
    jsr VT100_TEXT_RESET
    lda " "
    jsr ACIA_SEND_CHAR
    lda " "
    jsr ACIA_SEND_CHAR
    rts

; A = 1..7 → VT100_BG_*
set_bg_color:
    cmp 0x01
    beq .cyan
    cmp 0x02
    beq .yellow
    cmp 0x03
    beq .magenta
    cmp 0x04
    beq .green
    cmp 0x05
    beq .red
    cmp 0x06
    beq .blue
    ; 7 L = white
    jmp VT100_BG_WHITE
.cyan:
    jmp VT100_BG_CYAN
.yellow:
    jmp VT100_BG_YELLOW
.magenta:
    jmp VT100_BG_MAGENTA
.green:
    jmp VT100_BG_GREEN
.red:
    jmp VT100_BG_RED
.blue:
    jmp VT100_BG_BLUE

draw_hud:
    jsr VT100_TEXT_RESET
    ldd HUD_ROW
    lde HUD_COL
    jsr VT100_CURSOR_POSITION
    jsr VT100_FG_YELLOW
    ldd hud_score[15:8]
    lde hud_score[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET
    lda score_lo
    sta MATH16_A
    lda score_hi
    sta MATH16_A+1
    jsr ACIA_SEND_DECIMAL16S

    lda HUD_ROW
    clc
    adc 0x02
    tad
    lde HUD_COL
    jsr VT100_CURSOR_POSITION
    jsr VT100_FG_GREEN
    ldd hud_lines[15:8]
    lde hud_lines[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET
    lda lines_lo
    sta MATH16_A
    lda lines_hi
    sta MATH16_A+1
    jsr ACIA_SEND_DECIMAL16S

    lda HUD_ROW
    clc
    adc 0x04
    tad
    lde HUD_COL
    jsr VT100_CURSOR_POSITION
    jsr VT100_FG_CYAN
    ldd hud_level[15:8]
    lde hud_level[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET
    lda level
    clc
    adc 0x01                ; display 1-based
    jsr ACIA_SEND_DECIMAL

    lda HUD_ROW
    clc
    adc 0x06
    tad
    lde HUD_COL
    jsr VT100_CURSOR_POSITION
    lda paused
    beq .not_paused
    jsr VT100_FG_RED
    jsr VT100_TEXT_BOLD
    ldd hud_paused[15:8]
    lde hud_paused[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET
    rts
.not_paused:
    ldd hud_clear[15:8]
    lde hud_clear[7:0]
    jsr ACIA_SEND_STRING
    rts

draw_next:
    lda piece_type
    sta saved_type

    lda HUD_ROW
    clc
    adc 0x08
    tad
    lde HUD_COL
    jsr VT100_CURSOR_POSITION
    jsr VT100_FG_MAGENTA
    ldd hud_next[15:8]
    lde hud_next[7:0]
    jsr ACIA_SEND_STRING
    jsr VT100_TEXT_RESET

    ; Clear 4x4 preview area
    lda 0x00
    sta cell_i
.dn_clear:
    lda cell_i
    lsr a
    lsr a
    sta cy
    lda cell_i
    and 0x03
    sta cx
    lda HUD_ROW
    clc
    adc 0x09
    clc
    adc cy
    tad
    lda HUD_COL
    clc
    adc cx
    clc
    adc cx
    tae
    jsr VT100_CURSOR_POSITION
    lda " "
    jsr ACIA_SEND_CHAR
    lda " "
    jsr ACIA_SEND_CHAR
    inc cell_i
    lda cell_i
    cmp 0x10
    bne .dn_clear

    ; Draw next piece shape into preview
    lda next_type
    sta piece_type
    lda 0x00
    sta test_rot
    jsr get_shape_ptr
    ldx 0x00
    lda de,x
    sta shape0
    inx
    lda de,x
    sta shape1
    lda next_type
    clc
    adc 0x01
    sta cell_color

    lda 0x00
    sta cell_i
.dn_draw:
    jsr cell_bit_set
    beq .dn_skip
    lda cell_i
    and 0x03
    sta cx
    lda cell_i
    lsr a
    lsr a
    sta cy
    lda HUD_ROW
    clc
    adc 0x09
    clc
    adc cy
    tad
    lda HUD_COL
    clc
    adc cx
    clc
    adc cx
    tae
    jsr VT100_CURSOR_POSITION
    lda cell_color
    jsr set_bg_color
    lda " "
    jsr ACIA_SEND_CHAR
    lda " "
    jsr ACIA_SEND_CHAR
    jsr VT100_TEXT_RESET
.dn_skip:
    inc cell_i
    lda cell_i
    cmp 0x10
    bne .dn_draw

    lda saved_type
    sta piece_type
    rts

; =====================================================
; Cursor hide/show + short delay
; =====================================================
hide_cursor:
    ldd hide_cur[15:8]
    lde hide_cur[7:0]
    jsr ACIA_SEND_STRING
    rts

show_cursor:
    ldd show_cur[15:8]
    lde show_cur[7:0]
    jsr ACIA_SEND_STRING
    rts

short_delay:
    ; Light pacing between polls; mixes RNG
    lda rng_state
    eor INT_TIMER_COUNTER_LSB
    sta rng_state
    ldx 0x06
.sd_x:
    ldy 0x80
.sd_y:
    dey
    bne .sd_y
    dex
    bne .sd_x
    rts

; =====================================================
; Data — piece masks (2 bytes × 4 rotations × 7 types)
; Nibble layout: byte0 hi=row0, lo=row1; byte1 hi=row2, lo=row3
; Within nibble: bit3=col0 .. bit0=col3
; try_rotate advances rot 0→1→2→3: each state is a 90° CCW
; rotation of the previous 4×4 mask (spawn orientation kept).
; =====================================================
pieces:
    ; I
    #d 0x0F, 0x00
    #d 0x44, 0x44
    #d 0x00, 0xF0
    #d 0x22, 0x22
    ; O
    #d 0x06, 0x60
    #d 0x06, 0x60
    #d 0x06, 0x60
    #d 0x06, 0x60
    ; T (stem down, right, up, left)
    #d 0x0E, 0x40
    #d 0x04, 0x64
    #d 0x02, 0x70
    #d 0x26, 0x20
    ; S
    #d 0x06, 0xC0
    #d 0x04, 0x62
    #d 0x03, 0x60
    #d 0x46, 0x20
    ; Z
    #d 0x0C, 0x60
    #d 0x02, 0x64
    #d 0x06, 0x30
    #d 0x26, 0x40
    ; J
    #d 0x08, 0xE0
    #d 0x02, 0x26
    #d 0x07, 0x10
    #d 0x64, 0x40
    ; L
    #d 0x02, 0xE0
    #d 0x06, 0x22
    #d 0x07, 0x40
    #d 0x44, 0x60

cell_masks:
    #d 0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01

title_msg:
    #d 0x0A, 0x0D
    #d "  === OTTO TETRIS ===", 0x0A, 0x0D
    #d "  VT100 color edition", 0x0A, 0x0D
    #d "  A/D move  W/Space rotate  S soft  Enter hard", 0x0A, 0x0D
    #d "  P pause   Q quit", 0x0A, 0x0D
    #d "  Press any key to start...", 0x0A, 0x0D, 0x00

banner:
    #d "OTTO TETRIS", 0x00

help_msg:
    #d "A/D move  W rot  S drop  Enter hard  P pause  Q quit", 0x00

hud_score:
    #d "SCORE ", 0x00
hud_lines:
    #d "LINES ", 0x00
hud_level:
    #d "LEVEL ", 0x00
hud_next:
    #d "NEXT", 0x00
hud_paused:
    #d "PAUSED", 0x00
hud_clear:
    #d "      ", 0x00

gameover_msg:
    #d " GAME OVER ", 0x00
again_msg:
    #d "Play again? Y/N", 0x00
bye_msg:
    #d "Thanks for playing Otto Tetris!", 0x0A, 0x0D, 0x00

hide_cur:
    #d 0x1B, "[?25l", 0x00
show_cur:
    #d 0x1B, "[?25h", 0x00
