; Otto Link v0 — constants + workspace (include early from apps).
; Spec: docs/otto-link-protocol.md

#once

#const OL_BASE = 0xEC00

#const OL_SOF0          = 0xA5
#const OL_SOF1          = 0x5A
#const OL_VER_FLAGS     = 0x10

#const OL_CH_LINK       = 0x00
#const OL_CH_DISP       = 0x01
#const OL_CH_INPUT      = 0x02
#const OL_CH_NET        = 0x03

#const OL_LINK_HELLO    = 0x01
#const OL_LINK_EXIT     = 0x02
#const OL_LINK_PING     = 0x03
#const OL_LINK_PONG     = 0x04
#const OL_LINK_ERROR    = 0x05

#const OL_DISP_MODE     = 0x01
#const OL_DISP_CLEAR    = 0x02
#const OL_DISP_FB       = 0x03
#const OL_DISP_XOR_SPRITE = 0x04

#const OL_INPUT_KEY       = 0x01
#const OL_INPUT_KEY_ASCII = 0x02

#const OL_NET_STATUS    = 0x01
#const OL_NET_HTTP_REQ  = 0x02
#const OL_NET_HTTP_RESP = 0x03

#const OL_CAP_DISP      = 0x01
#const OL_CAP_INPUT     = 0x02
#const OL_CAP_NET       = 0x04
#const OL_CAP_XOR       = 0x08

#const OL_FB_W          = 256
#const OL_FB_H          = 192

#const OL_SEQ           = OL_BASE + 0x00
#const OL_FLAGS         = OL_BASE + 0x01
#const OL_CH            = OL_BASE + 0x02
#const OL_CMD           = OL_BASE + 0x03
#const OL_RX_SEQ        = OL_BASE + 0x04
#const OL_LEN           = OL_BASE + 0x05
#const OL_RX_ST         = OL_BASE + 0x06
#const OL_RX_HDR_I      = OL_BASE + 0x07
#const OL_RX_GOT        = OL_BASE + 0x08
#const OL_TMP           = OL_BASE + 0x09
#const OL_TMP2          = OL_BASE + 0x0A
#const OL_WAIT_LO       = OL_BASE + 0x0B
#const OL_WAIT_HI       = OL_BASE + 0x0C
#const OL_XOR           = OL_BASE + 0x0D
#const OL_TX_I          = OL_BASE + 0x0E
#const OL_PAD           = OL_BASE + 0x0F

#const OL_RX_HDR        = OL_BASE + 0x10
#const OL_PAYLOAD       = OL_BASE + 0x20
#const OL_TX_BUF        = OL_BASE + 0x120

#const OL_F_ACTIVE      = 0x01

#const OL_ST_HUNT0      = 0x00
#const OL_ST_HUNT1      = 0x01
#const OL_ST_HDR        = 0x02
#const OL_ST_PAY        = 0x03
