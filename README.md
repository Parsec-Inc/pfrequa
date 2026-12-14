# pfrequa

Mostra ao vivo quais frequências o PC está tocando (todo o som, inclusive no fone Bluetooth), toca um tom em qualquer frequência e equaliza o som do sistema inteiro.

- **Espectro** de 20 Hz a 20 kHz, com escala em dBFS (0 é o máximo do sinal digital), a frequência mais alta do momento, a nota mais próxima e o nível.
- **Cursor**: mostra o nível exato (dBFS) de uma frequência. Com `t`, toca um tom nela pela saída padrão.
- **Equalizador** de 10 bandas (31 Hz a 16 kHz, ±12 dB) para todo o PC. Fica ligado com o pfrequa fechado e depois de reiniciar.

## Uso

```sh
pfrequa
```

| Tecla | Ação |
| --- | --- |
| `←` / `→` | move o cursor um semitom (`Shift`: 1 Hz) |
| clique | põe o cursor na frequência clicada |
| `f` | digita a frequência do cursor em Hz |
| `t` | liga/desliga o tom na frequência do cursor |
| `+` / `-` | volume do tom |
| `Tab` | alterna entre espectro e equalizador |
| `↑` / `↓` | escolhe a banda (no equalizador) |
| `←` / `→` | ganho da banda (no equalizador) |
| `0` | zera a banda |
| `e` | liga/desliga o equalizador |
| `q` | sair |

## Como funciona

- A captura usa `parec` no monitor da saída padrão (`@DEFAULT_MONITOR@`). Com o equalizador ligado, o WirePlumber passa a captura pela entrada dele, então o espectro mostra o som antes do equalizador.
- O tom é tocado com o `pacat`.
- O equalizador é um *filter-chain* do PipeWire em `~/.config/pipewire/filter-chain.conf.d/pfrequa-eq.conf`: o arquivo existir é o que o liga. Os ganhos ficam em `~/.config/pfrequa/gains`.
- `e` habilita ou desabilita o `filter-chain.service` do usuário. Como é um filtro inteligente do WirePlumber, ele entra na frente da saída padrão e acompanha a troca de fone.
- Mudar um ganho aplica na hora com `pw-cli set-param`, sem reiniciar nada.

Precisa de PipeWire com `pipewire-pulse` e WirePlumber 0.5 ou mais novo.

## Instalação

```sh
cargo install --path .
```

Ou baixe `pfrequa-x86_64-linux` da última release (binário estático musl).
