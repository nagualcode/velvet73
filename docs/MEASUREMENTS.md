# Medições em pianos reais (v0.5, 2026-12-25)

Registro do que foi medido em gravações de Rhodes de verdade para refazer o gerador de som na v0.5: o que cada número diz, de onde veio, quanto o modelo se afasta dele e o que foi tentado e descartado. Os scripts de identificação ficaram fora do repositório porque dependem de áudio de terceiros; as constantes que saíram deles estão em `src/dsp/keys.rs`, `knock.rs`, `halo.rs` e `suitcase.rs`.

**Etiquetas:** [MEDIDO] lido de gravação · [CALCULADO] saiu de um modelo físico nosso · [DESIGN] escolha nossa · [NÃO CONFIRMADO].

## 1. Fontes

| Sigla | Piano | Conteúdo | Licença e uso |
|---|---|---|---|
| **JR** | Stage 73 de 1977, saída direta da harpa | jRhodes3d, de J. Learman: 15 notas × 5 intensidades, com equalização e redução de ruído do autor | CC BY 4.0. Crédito: "jRhodes3d - https://github.com/sfzinstruments/jlearman.jRhodes3d". Só medição; nenhum áudio incluído |
| **MB** | Mark I 73 de Matt Blostein, DI sem tratamento | 3 notas × 2 intensidades (repositório `jstolberg`) | sem licença declarada. Só medição |
| **RWC** | Suitcase 73 | RWC Instrument Database: as 73 teclas em F/M/P, staccato, pedal e vibrato ligado | CC BY-NC 4.0. Só medição; nenhum áudio incluído |
| Caixa | 4 respostas de Twin 2×12 publicadas por terceiros | só a estatística (contorno médio e ondulação) | nenhuma resposta copiada |

## 2. O que estava errado na v0.4.2

Com o mesmo latido (H2 em relação à fundamental), D4 (62), 150 ms depois do golpe, dB re H1:

| | H2 | H3 | H4 | H5 | H6 | H7 |
|---|---|---|---|---|---|---|
| Real (JR) | −11 | −15 | −30 | −43 | −46 | −63 |
| v0.4.2 | −9 | **−8** | **−23** | **−26** | **−33** | **−50** |
| v0.5 | −11 | −15 | −30 | −47 | −47 | −60 |

- **Curva do captador:** a ponta sobre um cone dava H3 a H7 de 7 a 20 dB acima do real. Era a maior parte do "sintético".
- **Modos de flexão:** o 3º modo estava 15–20 dB alto demais e gerava bandas laterais metálicas em 3–12 kHz.
- **Sem batida:** os pianos reais têm uma pancada surda 30 dB abaixo da nota; o nosso não tinha nenhuma.
- **Decaimento em dois estágios (62 % / 38 %):** não existe nas gravações. Em toques leves a fundamental é uma exponencial só, dentro de 0,1–0,9 dB por 14 s. A leitura da patente de 1961 que sustentava isso caiu [MEDIDO].
- **Abafador:** cortava rápido demais e sem o som do feltro.

## 3. Captador

Um piano sustentando uma nota é uma senoide passando por uma curva fixa Φ(altura) e por uma cadeia linear: as fases dos harmônicos ficam constantes no tempo [MEDIDO]. Com a amplitude caindo sozinha, cada instante de cada nota dá um ponto da curva.

- Um polo em **cunha, com a aresta atravessada ao balanço** (meia-largura 0,3 mm, flancos de 45°), explica os harmônicos com erro mediano de 0,1–0,5 dB nas notas médias e agudas. Cone e plato ficam piores.
- A curva vem de um cálculo por elementos de contorno (`tools/pickup_bem.py`): polo e tine como corpos de permeabilidade alta. A malha deixava um chão de harmônicos a −75 dB; ajustar a solução a uma base analítica o levou abaixo de −95 dB (`tools/gen_pickup_table.py`).
- Alturas e folgas encontradas: JR ≈ 2,0 mm e 0,87 mm (média geométrica); RWC ≈ 0,95 e 1,4 mm. O padrão da v0.5 fica no meio (1,55 e ≈ 1,2 mm).
- **Dispersão real entre teclas vizinhas:** fator de ~1,6 na altura e na folga. O plugin usa bem menos (Condition amplia), porque um piano tão desigual soaria como defeito [DESIGN].

## 4. Tine, martelo e barra de tom

| Grandeza | Valor | Evidência |
|---|---|---|
| Viga cônica com mola | massa e posição da mola resolvidas para dar a nota e o 2º modo medidos; 3º, 4º e 5º saem em 20,7 / 39,7 / 63 (gravações: 20,5 / 38,5 / 61,5) | [CALCULADO], `tools/gen_tine_table.py` |
| Linha de golpe | 77 mm do bloco em F1, 48 em E2, 25 em G3, 10 em B4 | [MEDIDO] por ajuste nas 5 intensidades de cada nota |
| Dureza da ponta (N/mm^1,5) | 1,4 em F1, 8 em A2, 21 em G3, 45 em F4, ~600 em C6 | [MEDIDO] idem |
| Contato resultante | 4,5 ms no grave a 0,4 ms no agudo | [CALCULADO] |
| Perda da fundamental | 1,3 dB/s em E1, 2,8 em C4, 7 em E5, 34 em E7, mais um termo que cresce com o balanço | [MEDIDO] JR + RWC |
| Afinação sob golpe forte | cai ≈ 900 cents × (A/L)²: 6 cents em D3 a 6,8 mm | [MEDIDO] |
| 2º modo ("sino") | 7,2–7,4 × a nota até E5, 6,2–6,6 no topo; −41 a −48 dB; perda mínima (30 dB/s) perto de F4 | [MEDIDO] |
| 3º modo | 20,5 × no grave, 19 × em C4; −45 a −60 dB; só 14 dB/s abaixo de C3: é o tinido que sobra | [MEDIDO] |
| Barra de tom | 0,67 × a nota no grave, 0,5 no meio. Bandas laterais entre os harmônicos no golpe, E2 a D3: −21 a −36 dB no JR, −24 a −39 no modelo; aos 0,2 s, −26 a −40 contra −35 a −47. Fica do lado limpo em E2 por causa da queixa do grave na v0.4 (CIRCUIT.md §12) | [MEDIDO] + [DESIGN] |

## 5. A batida, a queda da tecla e o abafador

- **Batida.** Nas notas acima de C6, cujo som começa acima da faixa, sobra entre 45 Hz e 1,4 kHz um "toc" 30–35 dB abaixo do pico, igual em toque forte e fraco. Abaixo de 320 Hz os três pianos concordam em 20 modos (31,6 … 318 Hz); acima, só o nível e a queda por oitava. Queda: 50–160 dB/s abaixo de 180 Hz, ~400 dB/s em 360–720 Hz.
- **Hipótese descartada:** a harpa inteira balançar junto. Se fosse isso, um agudo forte com pedal faria os tines graves soarem 36–50 dB mais do que soam na gravação. A batida é local.
- **Tines livres com pedal.** Na escala cromática pedalada, o tine de 104 Hz aparece sempre no mesmo nível (±1 dB) com qualquer das 30 teclas graves golpeada: −16 dB re a nota em F, −30 em M, −50 em P. Quem os excita é a tecla batendo no fundo, não o martelo. Cai ~20 dB por oitava acima de 110 Hz.
- **Abafador.** Pousa em 20–40 ms e segura a 140–600 dB/s, com uma cauda mais lenta que a barra devolve. A altura quase não muda (0–50 cents). Clique do feltro a −45 a −55 dB.

## 6. Vibrato do Suitcase

Escala com o vibrato ligado, um canal, 3,36 Hz: cada lado **acende em ~10 ms, segura meio ciclo e apaga em ~100 ms**, até metade da amplitude. Nem senoide nem quadrada. A profundidade máxima do Intensity e o divisor de caixas são [DESIGN].

## 7. Quanto falta

Distância ponderada (dB) entre a gravação e o melhor toque do modelo: nível de cada harmônico em 7 instantes, o que há entre eles, 44 bandas auditivas a cada 10 ms no ataque, 22 a cada 2 ms nos primeiros 30 ms.

| Comparação | v0.4.2 | v0.5 | Dois pianos reais entre si |
|---|---|---|---|
| Contra o JR (15 notas, 65 gravações), piano de onde saíram as constantes do golpe e do captador | 7,4 | **4,5** | |
| Contra o RWC (15 notas, 75 gravações), de onde saíram só perdas, batida, abafador e nível | 8,5 | **6,4** | 6,8 |

A segunda linha é a que interessa: a v0.5 está tão perto do RWC quanto o JR está. Ajustando as constantes tecla por tecla ao JR, a distância cai para 1,8–3,6 dB: a estrutura do modelo comporta um piano específico, e o que separa a tendência geral dele é a voz de cada tecla.

Energia por banda nos primeiros 50 ms, modelo menos real (27 gravações, mediana): −3, 0, 0, 0, 0, +2 dB de 40 Hz a 12 kHz.

## 8. Toque

A curva de velocidade foi refeita para manter o que o dono do plugin acertou de ouvido na v0.2 e na v0.4: a cada velocidade, a mesma força de parciais (ponderação A) sobre a fundamental que o motor antigo dava, entre MIDI 41 e 70. F3: H2 em −19 dB a 64, −12 a 80, −3 a 100, +6 a 127.

## 9. O que não foi confirmado

- Ninguém ouviu a v0.5 ainda. As medidas dizem que ela se parece com um Rhodes; não dizem que soa bem.
- A cadeia de gravação de cada fonte entrou como uma curva suave estimada; ±2 dB nela mudam H2/H3 na mesma medida.
- Teclas acima de E6 têm só duas notas do JR e uma do MB.
- Massa do martelo fixa em 7,5 g: só a razão entre massa e dureza é visível no áudio.
- A caixa do Suitcase não foi medida.
