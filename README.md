# pfrequa

Mostra ao vivo quais frequências o PC está tocando (todo o som, inclusive no fone Bluetooth), toca um tom em qualquer frequência e equaliza o som do sistema inteiro.

- **Espectro** de 20 Hz a 20 kHz, com escala em dBFS (0 é o máximo do sinal digital), a frequência mais alta do momento, a nota mais próxima e o nível.
- **Escuta**: estimativa de quantos dB SPL chegam ao ouvido, pelo nível médio do som e pelo volume do sistema. Fica vermelha acima de 85 dB SPL. É só uma estimativa (erra por uns 10 dB); calibre com `--spl-full-scale`.
- **Cursor**: mostra o nível exato (dBFS) de uma frequência. Com `t`, toca um tom nela pela saída padrão.
- **Equalizador** de 11 bandas fixas (31 Hz a 20 kHz, ±12 dB) mais bandas extras em qualquer frequência, com largura ajustável, para todo o PC. Fica ligado com o pfrequa fechado e depois de reiniciar.

## Uso

```sh
pfrequa
pfrequa --spl-full-scale 95   # calibra a estimativa de escuta para o seu fone
```

A estimativa supõe que o fone produz 100 dB SPL com o sinal no máximo e o volume em 100%. Se tiver um medidor de nível sonoro (ou um app de decibelímetro no celular encostado no fone), toque algo, compare e ajuste o `--spl-full-scale` pela diferença.

| Tecla | Ação |
| --- | --- |
| `←` / `→` | move o cursor um semitom (`Shift`: 1 Hz) |
| clique | põe o cursor na frequência clicada |
| `f` | digita a frequência do cursor em Hz (no espectro) |
| `t` | liga/desliga o tom na frequência do cursor |
| `+` / `-` | volume do tom |
| `Tab` | alterna entre espectro e equalizador |
| `↑` / `↓` | escolhe a banda (no equalizador) |
| `←` / `→` | ganho da banda (no equalizador) |
| `0` | zera a banda |
| `[` / `]` | banda mais larga / mais estreita (no equalizador) |
| `f` | cria uma banda extra na frequência digitada (no equalizador) |
| `x` | apaga a banda extra selecionada |
| `e` | liga/desliga o equalizador |
| `q` | sair |

## Como funciona

- A captura usa `parec` no monitor da saída padrão (`@DEFAULT_MONITOR@`). Com o equalizador ligado, o WirePlumber passa a captura pela entrada dele, então o espectro mostra o som antes do equalizador.
- O tom é tocado com o `pacat`.
- O equalizador é um *filter-chain* do PipeWire em `~/.config/pipewire/filter-chain.conf.d/pfrequa-eq.conf`: o arquivo existir é o que o liga. As bandas ficam em `~/.config/pfrequa/gains` (Hz, Q e ganho por linha).
- `e` habilita ou desabilita o `filter-chain.service` do usuário. Como é um filtro inteligente do WirePlumber, ele entra na frente da saída padrão e acompanha a troca de fone.
- Mudar ganho ou largura aplica na hora com `pw-cli set-param`. Criar ou apagar uma banda extra reinicia o filtro (corte de som curto).

Precisa de PipeWire com `pipewire-pulse` e WirePlumber 0.5 ou mais novo.

## Instalação

```sh
cargo install --path .
```

Ou baixe `pfrequa-x86_64-linux` da última release (binário estático musl).
