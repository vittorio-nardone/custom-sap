#once

; ============================================================
; BUILD CONFIGURATION
;
; BUILD_SELFTEST controls the build type:
;   0 = Release: no hardware self-test, includes TinyPascal P-Machine
;   1 = Self-test: includes CPU/math/float tests, omits P-Machine
;
; The three ROM banks (0x0000-0x5FFF) are always treated as a
; single contiguous 24 KB address space.
; ============================================================

#const BUILD_SELFTEST = 0
