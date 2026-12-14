# pfrequa

Mostra ao vivo quais frequências o PC está tocando (todo o som, inclusive no fone Bluetooth), toca um tom em qualquer frequência e equaliza o som do sistema inteiro.

- **Espectro** de 20 Hz a 20 kHz, com escala em dB, a frequência mais alta do momento, a nota mais próxima e o nível.
- **Cursor**: mostra o nível exato (dB) de uma frequência. Com `t`, toca um tom nela pela saída padrão.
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

- A captura usa `parec` no monitor da saída padrão (`@DEFAULT_MONITOR@`). Então o espectro mostra o que você ouve, já com o equalizador aplicado.
- O tom é tocado com o `pacat`.
- O equalizador é um *filter-chain* do PipeWire. Ele fica em `~/.config/pipewire/filter-chain.conf.d/pfrequa-eq.conf`, que também guarda os ganhos.
- `e` habilita ou desabilita o `filter-chain.service` do usuário. Como é um filtro inteligente do WirePlumber, ele entra na frente da saída padrão e acompanha a troca de fone.
- Mudar um ganho aplica na hora com `pw-cli set-param`, sem reiniciar nada.

Precisa de PipeWire com `pipewire-pulse` e WirePlumber 0.5 ou mais novo.

## Instalação

```sh
cargo install --path .
```

Ou baixe `pfrequa-x86_64-linux` da última release (binário estático musl).
