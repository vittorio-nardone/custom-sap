; ============================================================
; Otto Link v0 — shared app library (approach A: source include)
; Spec: docs/otto-link-protocol.md
;
; From apps/*.asm:
;   #include "../lib/otto_link/otto_link_consts.asm"   ; top (with symbols)
;   ... app code ...
;   #include "../lib/otto_link/otto_link.asm"          ; end of #bank ram
;
; Public API (destroys A/X/Y/D/E unless noted):
;   otto_link_init
;   otto_link_enter     — CSI enter + wait HELLO; C=1 ok
;   otto_link_exit      — send LINK.EXIT; C=1
;   otto_link_tx        — OL_CH/CMD/LEN/PAYLOAD; C=1
;   otto_link_poll      — C=1 if frame ready in OL_*
;   otto_link_ping      — PING + wait PONG; C=1
;   otto_link_disp_mode / otto_link_disp_clear
;   otto_link_selftest  — offline XOR check; C=1 pass
; ============================================================

#once
#include "otto_link_consts.asm"

; ------------------------------------------------------------
otto_link_init:
    lda 0x01
    sta OL_SEQ
    lda 0x00
    sta OL_FLAGS
    sta OL_RX_ST
    sta OL_RX_HDR_I
    sta OL_RX_GOT
    sta OL_LEN
    rts

; ------------------------------------------------------------
otto_link_enter:
    ; CSI then wait HELLO; if HELLO missed but VGA32 did enter, PING/PONG still confirms.
    lda 0x03
    sta OL_TMP2
.enter_attempt:
    jsr otto_link_init
    lda 0x1B
    jsr ACIA_SEND_CHAR
    lda "["
    jsr ACIA_SEND_CHAR
    lda "?"
    jsr ACIA_SEND_CHAR
    lda "7"
    jsr ACIA_SEND_CHAR
    lda "7"
    jsr ACIA_SEND_CHAR
    lda "0"
    jsr ACIA_SEND_CHAR
    lda "0"
    jsr ACIA_SEND_CHAR
    lda "h"
    jsr ACIA_SEND_CHAR

    ; ~50 ms for VGA32 to drain CSI and arm Link.
    ldx 0xA0
.enter_delay_x:
    ldy 0xFF
.enter_delay_y:
    dey
    bne .enter_delay_y
    dex
    bne .enter_delay_x

    ; Wall-clock wait for HELLO via 10 Hz timer (~1.5 s).
    lda INT_TIMER_COUNTER_LSB
    sta OL_WAIT_LO
    lda 0x10                    ; 16 ticks
    sta OL_WAIT_HI
.enter_hello_wait:
    jsr otto_link_poll
    bcc .enter_hello_tick
    lda OL_CH
    cmp OL_CH_LINK
    bne .enter_hello_tick
    lda OL_CMD
    cmp OL_LINK_HELLO
    bne .enter_hello_tick
.enter_ok:
    lda OL_FLAGS
    ora OL_F_ACTIVE
    sta OL_FLAGS
    sec
    rts
.enter_hello_tick:
    lda INT_TIMER_COUNTER_LSB
    cmp OL_WAIT_LO
    beq .enter_hello_wait
    sta OL_WAIT_LO
    dec OL_WAIT_HI
    bne .enter_hello_wait

    ; HELLO lost — probe with PING (works if CSI already put VGA32 in Link).
    jsr otto_link_ping
    bcs .enter_ok

    dec OL_TMP2
    bne .enter_attempt
    clc
    rts

; ------------------------------------------------------------
otto_link_exit:
    lda OL_CH_LINK
    sta OL_CH
    lda OL_LINK_EXIT
    sta OL_CMD
    lda 0x00
    sta OL_LEN
    jsr otto_link_tx
    lda 0x00
    sta OL_FLAGS
    jsr otto_link_init
    sec
    rts

; ------------------------------------------------------------
otto_link_tx:
    lda OL_LEN
    cmp 0xFB
    bcc .tx_len_ok
    clc
    rts
.tx_len_ok:
    lda OL_SOF0
    sta OL_TX_BUF
    lda OL_SOF1
    sta OL_TX_BUF + 1
    lda OL_VER_FLAGS
    sta OL_TX_BUF + 2
    lda OL_CH
    sta OL_TX_BUF + 3
    lda OL_CMD
    sta OL_TX_BUF + 4
    lda OL_SEQ
    sta OL_TX_BUF + 5
    inc OL_SEQ
    lda OL_LEN
    sta OL_TX_BUF + 6

    ldx 0x00
.tx_copy:
    cpx OL_LEN
    beq .tx_copied
    lda OL_PAYLOAD,x
    sta OL_TX_BUF + 7,x
    inx
    jmp .tx_copy
.tx_copied:
    lda 0x00
    sta OL_XOR
    lda OL_LEN
    clc
    adc 0x05
    sta OL_TMP
    ldx 0x00
.tx_xor:
    lda OL_TX_BUF + 2,x
    eor OL_XOR
    sta OL_XOR
    inx
    cpx OL_TMP
    bne .tx_xor
    ldx OL_LEN
    lda OL_XOR
    sta OL_TX_BUF + 7,x

    lda OL_LEN
    clc
    adc 0x08
    sta OL_TMP2
    ldx 0x00
.tx_send:
    cpx OL_TMP2
    beq .tx_done
    lda OL_TX_BUF,x
    phx
    jsr ACIA_SEND_CHAR
    plx
    inx
    jmp .tx_send
.tx_done:
    sec
    rts

; ------------------------------------------------------------
otto_link_poll:
.pol_loop:
    jsr ACIA_PULL_FROM_BUFFER
    bcs .pol_got
    ; Fallback: raw ACIA RX if IRQ buffer empty (serial IRQ off / race).
    lda ACIA_CONTROL_STATUS_ADDR
    bit ACIA_STATUS_REG_RECEIVE_DATA_REGISTER_FULL
    beq .pol_empty
    lda ACIA_RW_DATA_ADDR
.pol_got:
    jsr otto_link_rx_byte
    bcc .pol_loop
    sec
    rts
.pol_empty:
    clc
    rts

otto_link_rx_byte:
    sta OL_TMP
    lda OL_RX_ST
    cmp OL_ST_HUNT0
    beq .rx_h0
    cmp OL_ST_HUNT1
    beq .rx_h1
    cmp OL_ST_HDR
    beq .rx_hdr
    jmp .rx_pay

.rx_h0:
    lda OL_TMP
    cmp OL_SOF0
    bne .rx_fail
    lda OL_ST_HUNT1
    sta OL_RX_ST
    clc
    rts

.rx_h1:
    lda OL_TMP
    cmp OL_SOF1
    beq .rx_h1_ok
    cmp OL_SOF0
    beq .rx_h1_keep
    lda OL_ST_HUNT0
    sta OL_RX_ST
    clc
    rts
.rx_h1_keep:
    clc
    rts
.rx_h1_ok:
    lda OL_ST_HDR
    sta OL_RX_ST
    lda 0x00
    sta OL_RX_HDR_I
    clc
    rts

.rx_hdr:
    ldx OL_RX_HDR_I
    lda OL_TMP
    sta OL_RX_HDR,x
    inx
    stx OL_RX_HDR_I
    cpx 0x05
    bcc .rx_hdr_more
    lda OL_RX_HDR + 4
    cmp 0xFB
    bcc .rx_hdr_len_ok
    jsr .rx_reset
    clc
    rts
.rx_hdr_len_ok:
    sta OL_LEN
    lda 0x00
    sta OL_RX_GOT
    lda OL_ST_PAY
    sta OL_RX_ST
.rx_hdr_more:
    clc
    rts

.rx_pay:
    lda OL_RX_GOT
    cmp OL_LEN
    bcs .rx_xor
    ldx OL_RX_GOT
    lda OL_TMP
    sta OL_PAYLOAD,x
    inx
    stx OL_RX_GOT
    clc
    rts

.rx_xor:
    lda 0x00
    sta OL_XOR
    ldx 0x00
.rx_xor_hdr:
    lda OL_RX_HDR,x
    eor OL_XOR
    sta OL_XOR
    inx
    cpx 0x05
    bne .rx_xor_hdr
    ldx 0x00
.rx_xor_pay:
    cpx OL_LEN
    beq .rx_xor_done
    lda OL_PAYLOAD,x
    eor OL_XOR
    sta OL_XOR
    inx
    jmp .rx_xor_pay
.rx_xor_done:
    lda OL_TMP
    cmp OL_XOR
    bne .rx_bad
    lda OL_RX_HDR + 1
    sta OL_CH
    lda OL_RX_HDR + 2
    sta OL_CMD
    lda OL_RX_HDR + 3
    sta OL_RX_SEQ
    lda OL_RX_HDR + 4
    sta OL_LEN
    jsr .rx_reset
    sec
    rts
.rx_bad:
    jsr .rx_reset
.rx_fail:
    clc
    rts

.rx_reset:
    lda OL_ST_HUNT0
    sta OL_RX_ST
    lda 0x00
    sta OL_RX_HDR_I
    sta OL_RX_GOT
    rts

; ------------------------------------------------------------
otto_link_ping:
    lda OL_CH_LINK
    sta OL_CH
    lda OL_LINK_PING
    sta OL_CMD
    jsr otto_link_tx
    bcc .ping_fail

    lda 0x40
    sta OL_WAIT_HI
.ping_outer:
    lda 0xFF
    sta OL_WAIT_LO
.ping_inner:
    jsr otto_link_poll
    bcc .ping_next
    lda OL_CH
    cmp OL_CH_LINK
    bne .ping_next
    lda OL_CMD
    cmp OL_LINK_PONG
    bne .ping_next
    sec
    rts
.ping_next:
    dec OL_WAIT_LO
    bne .ping_inner
    dec OL_WAIT_HI
    bne .ping_outer
.ping_fail:
    clc
    rts

; ------------------------------------------------------------
otto_link_disp_mode:
    sta OL_PAYLOAD
    lda 0x01
    sta OL_LEN
    lda OL_CH_DISP
    sta OL_CH
    lda OL_DISP_MODE
    sta OL_CMD
    jmp otto_link_tx

otto_link_disp_clear:
    and 0x03
    sta OL_PAYLOAD
    lda 0x01
    sta OL_LEN
    lda OL_CH_DISP
    sta OL_CH
    lda OL_DISP_CLEAR
    sta OL_CMD
    jmp otto_link_tx

; ------------------------------------------------------------
otto_link_selftest:
    jsr otto_link_init
    lda OL_CH_LINK
    sta OL_CH
    lda OL_LINK_PING
    sta OL_CMD
    lda 0x04
    sta OL_LEN
    lda "p"
    sta OL_PAYLOAD
    lda "i"
    sta OL_PAYLOAD + 1
    lda "n"
    sta OL_PAYLOAD + 2
    lda "g"
    sta OL_PAYLOAD + 3
    lda 0x01
    sta OL_SEQ
    lda OL_SOF0
    sta OL_TX_BUF
    lda OL_SOF1
    sta OL_TX_BUF + 1
    lda OL_VER_FLAGS
    sta OL_TX_BUF + 2
    lda OL_CH
    sta OL_TX_BUF + 3
    lda OL_CMD
    sta OL_TX_BUF + 4
    lda OL_SEQ
    sta OL_TX_BUF + 5
    lda OL_LEN
    sta OL_TX_BUF + 6
    ldx 0x00
.st_cp:
    cpx OL_LEN
    beq .st_x
    lda OL_PAYLOAD,x
    sta OL_TX_BUF + 7,x
    inx
    jmp .st_cp
.st_x:
    lda 0x00
    sta OL_XOR
    lda OL_LEN
    clc
    adc 0x05
    sta OL_TMP
    ldx 0x00
.st_xl:
    lda OL_TX_BUF + 2,x
    eor OL_XOR
    sta OL_XOR
    inx
    cpx OL_TMP
    bne .st_xl
    lda OL_XOR
    cmp 0x06                ; protocol PING "ping" SEQ=1 vector
    bne .st_fail
    sec
    rts
.st_fail:
    clc
    rts
