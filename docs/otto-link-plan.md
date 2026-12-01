# Piano: Otto Link + terminale VGA32 unificato

Piano di implementazione per un firmware VGA32 unico (testo + grafica magra + Wi‑Fi)
e un protocollo seriale **Otto Link** multiplexato con VT100.  
Niente codice di prodotto finché le ipotesi sotto non sono validate su hardware.

**Stato:** Fase 0 chiusa (**Path U**); Fase 1 spec OK; Fase 2 avviata in OttoTerminal  
(session Link + FB off-screen; canvas VGA on-screen ancora TODO).  
Risultati lab: `docs/otto-link-spike-results.md`. Spec: `docs/otto-link-protocol.md`.  
**Branch:** `cursor/otto-link-implementation-plan-6f99`  
**Contesto correlato:** `devices/vga32/` (OttoTerminal + FabGL text-only oggi),
CHIP-8 VT100 su branch/PR separata, discussione modalità grafica / banda 115200.

### Decisioni di design (congelate per gli spike)

| Tema | Scelta |
|------|--------|
| Shell Otto | Sempre **VT100** (comportamento attuale) |
| Grafica | Sessione su richiesta; canvas pixel, non terminale mistoolto |
| Risoluzione target | **256×192 @ 4 colori**, scalata a timing VGA (es. 640×480) |
| Wi‑Fi | Obiettivo: **sempre disponibile** anche in grafica (Path U); Path B se H1/H3 falliscono |
| FabGL | Non obbligatorio a regime; spike B/C/E lo usano come gate pragmatico |
| Seriale | 115200 8N1 ACIA #1; enter Link `ESC [ ? 7700 h`; exit `LINK.EXIT` |
| Frame | `A5 5A \| VER/FLAGS \| CH \| CMD \| SEQ \| LEN \| PAYLOAD \| XOR` |
| Canali | LINK `0x00`, DISP `0x01`, INPUT `0x02`, NET `0x03` |
| NET | Disponibile in testo e grafica **se** H5; altrimenti solo text surface |
| CHIP-8 | Primo client naturale (64×32 / `XOR_SPRITE`); oggi è VT100 su altro branch |

---

## Obiettivo di prodotto (se le ipotesi reggono)

Un solo firmware sulla TTGO VGA32 che:

1. All’accensione offre **console VT100** (shell Otto, XMODEM/F10 come oggi).
2. Su richiesta passa a **canvas grafico** logico (target di progetto:
   **256×192 @ 4 colori**, scalato a VGA tipo 640×480), senza reboot di profilo.
3. Tiene **Wi‑Fi sempre disponibile** nella stessa sessione (anche in grafica).
4. Sulla stessa ACIA #1 @ 115200 supporta **VT100** e, in sessione negoziata,
   frame **Otto Link** (canali LINK / DISP / INPUT / NET).

FabGL non è un vincolo: l’abbandono è **condizionato** al successo degli spike.
Se gli spike falliscono, resta il piano B (profili di boot / restare su text-only).

---

## Ipotesi da validare (gate)

| ID | Ipotesi | Criterio di successo | Se fallisce |
|----|---------|----------------------|-------------|
| H1 | Su VGA32, **Wi‑Fi STA connesso** + HTTPS “leggero” coesistono con un FB **256×192 × 2 bpp** (4 colori) in PSRAM (o equivalente ≤ ~16–20 KiB) più scanout VGA | Heap INTERNAL e DMA con margine stabile (vedi metriche sotto); nessun reset WDT in 10+ min idle + 1 GET HTTPS | Abbassare a 160×120 o 2 colori; oppure rinunciare a “Wi‑Fi always-on in gfx” |
| H2 | Si può generare VGA **senza** (o con minimo) FabGL a quella risoluzione logica, scalata a schermo | Immagine stabile sul monitor; CPU1/IRQ accettabili; heap meglio o pari al path FabGL text | Rivalutare FabGL `VGA2`/`VGA4` + viewport, o piano B reboot |
| H3 | **Text surface ↔ canvas** senza reboot, con bridge UART ancora vivo | ≥20 cicli switch andata/ritorno; PS/2 e seriale ok; heap non collassa (frammentazione) | Switch solo via reboot/NVS (piano B già discusso) |
| H4 | Framing Otto Link e VT100 possono **coesistere nel tempo** (enter/exit), senza corrompere la shell | Enter → PING/PONG → Exit → prompt Otto ancora leggibile; desync recuperabile via SOF hunt | Semplificare (reboot in Link-only) |
| H5 | Canale **NET** usabile con canvas attivo (almeno `STATUS` + 1 GET a chunk) | Completa richiesta con Wi‑Fi on e FB on-screen; jitter accettabile | NET solo in text surface; gfx senza rete |

**Non** sono ipotesi di questo gate (si danno per ragionevoli fino a prova contraria):

- Banda 115200 sufficiente per CHIP-8 / dirty FB / sprite XOR (già analizzata).
- Otto a 1 MHz regge TX tight-loop sul filo (~87 µs/byte).

---

## Fase 0 — Validazione (primo step obbligatorio)

Obiettivo: **numeri su board**, non API definitive.

Implementazione spike (pronta da flashare): `devices/vga32/spikes/`  
(README + `build-spike.sh`). Template risultati: `docs/otto-link-spike-results.md`.  
Host framing / test senza board: `scripts/python/otto_link_framing.py`,
`otto_link_spike_host.py`, `test_otto_link_framing.py`.

### Spike A — Budget memoria (H1)

Sketch minimo:

1. Boot, stampa `heap_caps_get_free_size` per INTERNAL / DMA / SPIRAM.
2. `WiFi.begin` + wait connected; ristampa heap.
3. Alloca FB 256×192×2 bpp (provare SPIRAM, poi fallback INTERNAL).
4. Opzionale: un `WiFiClientSecure` GET piccolo (es. `catalog.json` head/body limitato).
5. Loop 10 minuti: heap min/max, nessuna allocazione che fallisce.

**Report atteso:** tabella heap per fase; go/no-go su 256×192×4 colori + Wi‑Fi.

### Spike B — VGA senza FabGL (H2)

Sketch che:

1. Porta un path VGA noto (bitluni / I2S VGA / altro già usato su VGA32).
2. Disegna pattern sul canvas 256×192 (o barre a 4 colori) e **scala** a timing 640×480.
3. Misura CPU e stabilità sync; confronta heap con Spike A.

**Report:** libreria candidata, risoluzione timing, note pinout TTGO, go/no-go.

### Spike C — Dual surface (H3)

Sul vincitore di B (o FabGL ristretto se B fallisce):

1. Modalità testo grezza (anche solo `print` riga, non VT100 completo).
2. Passaggio a canvas pieno schermo e ritorno, in loop.
3. PS/2 key echo ancora funzionante dopo N switch.

**Report:** API di switch proposta; fallimenti; necessità di reboot sì/no.

### Spike D — Seriale VT100 ↔ Link (H4)

Sul path C, con Otto in `simulate.py --serial-device` o hardware:

1. Default: echo/bridge VT100 (o passthrough).
2. Riconosce enter `ESC [ ? 7700 h` → stato Link: solo frame `A5 5A …`.
3. `LINK.PING` / `PONG`; `LINK.EXIT` → di nuovo testo.
4. Verifica che un prompt shell dopo EXIT non sia sporcato da byte residui.

**Report:** state machine; timeout; go/no-go multiplexing.

### Spike E — NET + gfx (H5) — solo se H1–H4 ok

1. Canvas attivo + `NET.STATUS` + un GET a chunk via frame (anche stub lato Otto).
2. Osservare jitter / heap durante il transfer.

**Exit Fase 0:** documento breve `docs/otto-link-spike-results.md` con go/no-go
per ipotesi e **scelta architetturale** vincolante:

- **Path U** (unificato): nuovo firmware, no FabGL (o FabGL ridotto), Wi‑Fi always-on.
- **Path B** (boot profiles): Console FabGL+Wi‑Fi vs Link gfx senza Wi‑Fi + reboot.
- **Path T** (solo testo): Otto Link rinviato; CHIP-8 resta VT100.

Nessuna fase successiva parte senza questo exit esplicito.

---

## Fase 1 — Specifica protocollo v0 (dopo gate)

Congelare in `docs/otto-link-protocol.md` (byte-level):

- Enter/exit VT100 ↔ Link (`CSI ?7700h` / `LINK.EXIT`).
- Frame: `A5 5A | VER/FLAGS | CH | CMD | SEQ | LEN | PAYLOAD | XOR`.
- Canali: `LINK`, `DISP`, `INPUT`, `NET` (NET può essere stub se H5 no).
- DISP v0: `MODE`, `CLEAR`, `FB`, `XOR_SPRITE` (CHIP-8), tetto risoluzione = quello validato.
- INPUT: key down/up.
- Caps bitmask da HELLO.

Implementazione ancora assente: solo spec + esempi hex di handshake.

---

## Fase 2 — Firmware VGA32 (path U o B)

### Se Path U

Sostituire progressivamente OttoTerminal:

1. Core: UART bridge, PS/2, VGA scanout, canvas + text surface.
2. VT100 subset necessario a Otto (cursor, colori base, erase, scroll se serve).
3. XMODEM + Wi‑Fi catalog (porting da `otto_wifi` / `otto_xmodem_send`).
4. State machine Otto Link + DISP/INPUT; NET se H5 ok.
5. UI F1/F10/F11 adattata (in gfx: overlay minimo o solo da text surface).

### Se Path B

Estendere OttoTerminal:

1. Voce menu / NVS “boot Link senza Wi‑Fi”.
2. Second init path grafico; Otto Link solo lì.
3. Enter da VT100 = richiesta reboot in Link (non switch in-process).

---

## Fase 3 — Lato Otto

**Approccio A (scelto):** libreria **sorgente condivisa** `lib/otto_link/` inclusa dalle app  
(non in kernel ROM — evita churn ABI EEPROM). Una sola implementazione del framing.

1. [x] Lib asm `otto_link` (consts + send/poll/enter/exit/ping/DISP helpers + selftest).
2. [x] Smoke `apps/otto_link_smoke.asm` (offline XOR; live se peer VGA32).
3. [x] **CHIP-8**: backend DISP se `otto_link_enter` ok; altrimenti VT100.
4. [x] Live host: bang/ping/disp-mode/clear/xor/exit su OttoTerminal; sim+CDC autorun fix.

---

## Fase 4 — Rete nel protocollo

Solo con H5 (o NET-only in text):

1. `NET.STATUS`, `HTTP_REQ`/`HTTP_RESP` chunked (payload ≤ 250).
2. App demo Otto (es. “fetch stringa” / orario / catalog mirror).
3. Documentare limiti (no socket raw day one se non serve).

---

## Fase 5 — Lucido

- Compatibilità minicom: default resta VT100.
- Versioning firmware + `CAPS`/protocol version.
- Aggiornare `devices/vga32/README.md`, `AGENTS.md` (cenni), catalog se serve.
- Test regressione shell + XMODEM + un gioco grafico.

---

## Ordine di lavoro consigliato (checklist)

- [x] **Fase 0A** — spike heap + Wi‑Fi + FB 256×192×2 bpp  
- [x] **Fase 0B** — spike VGA FabGL 4 bpp viewport (non-FabGL follow-up opzionale)  
- [x] **Fase 0C** — spike switch text ↔ canvas (VGA4+Terminal)  
- [x] **Fase 0D** — spike enter/exit Otto Link su seriale  
- [x] **Fase 0E** — spike NET + canvas  
- [x] Scrivere `docs/otto-link-spike-results.md` + scelta **Path U**  
- [x] **Fase 1** — spec protocollo v0 byte-level (`docs/otto-link-protocol.md`)  
- [ ] **Fase 2** — firmware Path U  
  - [x] Framing + session in OttoTerminal (`otto_link*`, enter/exit/PING, DISP FB RAM, INPUT, NET)  
  - [x] Canvas scanout on-screen (VGA4 / surface switch via `otto_link_gfx`)  
  - [x] F1/F10/F11 skipped while Link/gfx active (keys → INPUT)  
- [ ] **Fase 3** — libreria Otto + CHIP-8 backend  
  - [x] `lib/otto_link/` shared sources (approach A) + `otto_link_smoke`  
  - [x] CHIP-8 DISP backend (auto Link if HELLO; else VT100)  
- [ ] **Fase 4** — NET (H5 GO — in scope Path U; STATUS/HTTP already in session)  
- [ ] **Fase 5** — docs e regressione  

---

## Metriche suggerite (Fase 0)

Registrare sempre (idle e sotto carico):

- `MALLOC_CAP_INTERNAL` free / largest block  
- `MALLOC_CAP_DMA` free / largest block  
- `MALLOC_CAP_SPIRAM` free  
- Wi‑Fi RSSI / disconnect count  
- Frame VGA drop o glitch percepiti  
- Tempo switch text↔gfx (ms)  
- Round-trip `PING` Otto Link (ms)

Soglie indicative di go (da rifinire con i numeri reali):

- INTERNAL free **≥ 40 KiB** con Wi‑Fi up + FB allocato (margine TLS).  
- Largest INTERNAL block **≥ 16 KiB** (evitare frammentazione mortale).  
- Nessun reset in soak 10 min.

---

## Fuori scope (per ora)

- Framebuffer 640×480 multi-bit con Wi‑Fi always-on.  
- Emulazione VT100 completa tipo xterm.  
- Audio / mouse nel protocollo.  
- Sostituire CH376/ACIA #2.  
- Parallel video su `0x6800–0x7FFF` (altro progetto hardware).

---

## Riferimenti di design (bozza, non ancora spec normativa)

- Enter Link (da VT100): `ESC [ ? 7700 h`  
- Frame: `A5 5A | VER/FLAGS | CH | CMD | SEQ | LEN | PAYLOAD | XOR`  
- Canali: `0x00` LINK, `0x01` DISP, `0x02` INPUT, `0x03` NET  
- Target grafico di progetto: **256×192 @ 4 colori**, soggetto a H1  

Specifica normativa v0: **`docs/otto-link-protocol.md`** (congelata dopo exit Path U).
