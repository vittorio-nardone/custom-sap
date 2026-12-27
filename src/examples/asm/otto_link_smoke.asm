; @load-address 0x8400
; =====================================================
; Otto Link shared-library smoke test
; =====================================================
; 1) Offline selftest (XOR vector from protocol doc) — always runs
; 2) Optional live enter/ping/exit if VGA32 OttoTerminal is on ACIA #1
;
;   ./scripts/build-apps.sh apps/otto_link_smoke.asm
;   ./otto-sim --no-boot-tests --autorun --program roms/apps/current/asm/otto_link_smoke.bin \
;     --max-cycles 5000000 --quiet
; =====================================================

#include "../../asm/ruledef.asm"
#include "../../kernel/symbols.asm"
#include "../../lib/otto_link/otto_link_consts.asm"

#bankdef ram
{
    #addr 0x8400
    #size 0x6C00
    #outp 0
}

#bank ram

    ldd .banner[15:8]
    lde .banner[7:0]
    jsr ACIA_SEND_STRING

    jsr otto_link_selftest
    bcc .fail_self
    ldd .msg_self_ok[15:8]
    lde .msg_self_ok[7:0]
    jsr ACIA_SEND_STRING

    ldd .msg_live[15:8]
    lde .msg_live[7:0]
    jsr ACIA_SEND_STRING

    jsr otto_link_enter
    bcc .live_skip
    ldd .msg_hello[15:8]
    lde .msg_hello[7:0]
    jsr ACIA_SEND_STRING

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
    jsr otto_link_ping
    bcc .fail_ping
    ldd .msg_pong[15:8]
    lde .msg_pong[7:0]
    jsr ACIA_SEND_STRING

    lda 0x01
    jsr otto_link_disp_mode
    lda 0x00
    jsr otto_link_disp_clear

    jsr otto_link_exit
    ldd .msg_exit[15:8]
    lde .msg_exit[7:0]
    jsr ACIA_SEND_STRING

    ldd .msg_pass_live[15:8]
    lde .msg_pass_live[7:0]
    jsr ACIA_SEND_STRING
    rts

.live_skip:
    ldd .msg_no_peer[15:8]
    lde .msg_no_peer[7:0]
    jsr ACIA_SEND_STRING
    ldd .msg_pass_offline[15:8]
    lde .msg_pass_offline[7:0]
    jsr ACIA_SEND_STRING
    rts

.fail_self:
    ldd .msg_fail_self[15:8]
    lde .msg_fail_self[7:0]
    jsr ACIA_SEND_STRING
    rts

.fail_ping:
    ldd .msg_fail_ping[15:8]
    lde .msg_fail_ping[7:0]
    jsr ACIA_SEND_STRING
    jsr otto_link_exit
    rts

.banner:
    #d "Otto Link smoke (shared lib)", 0x0A, 0x0D, 0x00
.msg_self_ok:
    #d "selftest XOR: PASS", 0x0A, 0x0D, 0x00
.msg_live:
    #d "live: enter Link...", 0x0A, 0x0D, 0x00
.msg_hello:
    #d "HELLO ok", 0x0A, 0x0D, 0x00
.msg_pong:
    #d "PONG ok", 0x0A, 0x0D, 0x00
.msg_exit:
    #d "EXIT sent", 0x0A, 0x0D, 0x00
.msg_pass_live:
    #d "PASS (live)", 0x0A, 0x0D, 0x00
.msg_no_peer:
    #d "no Link peer (skip live)", 0x0A, 0x0D, 0x00
.msg_pass_offline:
    #d "PASS (offline selftest)", 0x0A, 0x0D, 0x00
.msg_fail_self:
    #d "FAIL selftest", 0x0A, 0x0D, 0x00
.msg_fail_ping:
    #d "FAIL ping", 0x0A, 0x0D, 0x00

#include "../../lib/otto_link/otto_link.asm"
