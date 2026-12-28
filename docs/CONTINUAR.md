# Continuar no Windows

## Preparar o PC (uma vez)
No Terminal do Windows:

```powershell
winget install Git.Git
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Feche e abra o Terminal. Baixe o repositório com `git clone`, abra a pasta no Claude Code e cole:

> Leia CLAUDE.md e docs/CONTINUAR.md. Rode testar.cmd e me diga se a barra abriu. Depois vamos corrigir os detalhes que eu encontrei, um por vez.

## Onde estamos (27 de dezembro de 2026)
- A primeira versão com a gota foi aberta em um PC com Windows 11 e **funcionou**. Há detalhes a melhorar, ainda não listados.
- O GitHub compila e testa cada envio à `main` em um Windows de verdade: em 27 de dezembro, 280 testes passaram (3 ficam de fora por padrão).
  O programa pronto fica em Actions, na execução mais recente, como `smooth-x64`.
- O pacote testado no PC foi compilado no Linux (alvo `windows-gnu`). O de `testar.cmd` usa o MSVC e também abriu e fechou direito.
- Para fechar uma cópia aberta com dois cliques em `smooth.exe`, use `smooth.exe --quit`; `fechar.cmd` encerra a de `testar.cmd` e a de `usar.cmd`.

## Detalhes a corrigir
- [x] A sombra do painel só aparecia no fim da gota. Agora corre junto, na ida e na volta (`Birth::at`, campo `shadow`).
- [x] Escolher em quais monitores a barra aparece: Ajustes > Barra (`Bar::on_screens` e `Bar::flip_screen` em `crates/core/src/config.rs`).
  No modo completo, a barra do Windows some de todos os monitores, também dos que ficaram sem a nossa.

## Modo completo (decidido em 28 de dezembro de 2026)
A barra fica embaixo, com espaço reservado, e só no monitor principal. Os outros dois ficam sem barra nenhuma, por escolha do dono do projeto.
- [x] `usar.cmd` abre sem `--try`.
- [x] Conferido em 28 de dezembro que a barra do Windows volta: ao fechar, ao derrubar o processo e depois de reiniciar o Explorer.
  Dois defeitos saíram daí. O Explorer travava enquanto a nossa barra rodava, porque um aviso de um ícone dele mesmo voltava para ele antes
  da resposta (`forward_later` em `tray.rs`). E a do Windows voltava em auto-ocultar, porque o pedido caía na nossa janela que ainda fechava
  (`restore` em `taskbar.rs`: só apaga a anotação quando o Explorer aceita).
- [ ] Usar por alguns dias e corrigir o que incomodar.
- [x] Abrir junto com o Windows: chave `Run` do usuário, valor `Smooth`, com `--home` apontando para `target\dados` (`start_line` em `install.rs`).
  Falta ver em uma entrada de verdade no Windows. Usa `target\fast\smooth.exe`: um `cargo clean` apaga o programa e os dados.

## As medidas de todos os painéis (feito)
Pedidas pelo dono do projeto em 28 de dezembro de 2026 e aplicadas no mesmo dia. As constantes estão em `crates/shell/src/views/mod.rs`.

| O quê | Medida | Onde está |
|---|---|---|
| Margem do painel | 18 nos quatro lados | `PAD` |
| Título do painel, com o ar embaixo | 32 | `TITLE` |
| Nome de uma parte sem botão | 36, com o texto no meio | `SECTION` |
| Entre cartões, opções e botões | 8 | `GAP` |
| Dentro do cartão, até a borda | 14 nos quatro lados | `INSET` |
| Cartão que começa e termina em texto | 8 em cima e 10 embaixo, que o olho vê como 14 | `ABOVE`, `BELOW` |
| Título de uma parte (como "Sessões") | 12 em cima e 12 embaixo do botão | `AIR` |
| Altura dos botões, também dos redondos | 26, com letra 12 | `BUTTON` |
| Altura de escolhas, abas e caixas de texto | 36 (30 dentro de um cartão dos ajustes) | `CONTROL` |
| Canto do cartão | 22 | `CARD` |
| Canto de opções e caixas de texto | 12 | `FIELD` |
| Letras | título 15, nome 13 a 13,5, texto 12 a 13, apoio 11,5 | |

Regras: a borda direita de ícones, números e botões cai na mesma linha; textos lado a lado usam o mesmo tamanho; medir em `--render` com
`scale=2`. Ficaram com medidas próprias, de propósito: o Alt+Tab e as prévias de janelas (não têm cartões), a primeira abertura, os menus e a foto da tela.

## Planos à espera do dono do projeto (28 de dezembro de 2026)
**Janelas.** Feito: a parte da barra, o painel com mapa por monitor, os desenhos de arrumação, a troca arrastando, Desfazer, o menu do botão direito,
Ctrl+Win+G (arruma, e de novo muda o desenho) e Ctrl+Win+Z (desfaz). Soltar uma janela no nome de outro monitor a leva para lá. Testado com janelas de
teste nos três monitores. Falta ver em uso com janelas do usuário. Imagens aprovadas em `design/janelas`. Ficou para depois:
1. Guardar arrumações com nome, com os aplicativos de cada lugar.
2. Só se fizer falta: manter arrumado sozinho quando uma janela abre ou fecha. Começa desligado.

**Status do Teams.** Feito: mudar pelo botão direito do ícone (o dono do projeto confirmou que muda) e a bolinha no ícone da barra. Conferidos com o ícone
de verdade: disponível, ocupado (numa foto) e o sininho. Falta ver ausente, não perturbe e offline.
**Capa do Stremio.** Feito: o cartaz vem do catálogo público do Stremio, pelo nome exato. Falta ver com um filme.

## Depois
1. ~~Visual Fumê: cores, tamanhos menores, bordas mais redondas.~~ Feito. As cores estão em `Palette::new` (`crates/shapes/src/color.rs`), os cantos em
   `views::radius` e as medidas da barra no começo de `views/bar.rs`. Ficou de fora a fonte do protótipo (`design/prototipo/fonts`).
2. ~~As partes da barra grudam e se soltam ao arrastar.~~ Feito: `Cling` em `crates/goo`, `Pool` em `crates/compose/src/goo.rs` e `stick`/`pour` em
   `crates/shell/src/overlay.rs`. É o único lugar em que o programa redesenha quadros, e só enquanto se arrasta.
3. Capa da música e faixa de luz do tema. (A pilha de avisos está pronta: `core::stack`, `Stack` em `state.rs` e `pile` em `overlay.rs`. O Alt+Tab em
   carrossel também: `views/switcher.rs` e `crates/compose/src/reel.rs`. Temas: `Skin` em `crates/shapes/src/color.rs`. Os filtros da busca estão prontos: `Scope` em `core::search`, `Bud` em `goo`, `Buds` em `compose`.)
4. Navegador de arquivos com bandeja.
5. Respostas rápidas do Teams e do WhatsApp. Ainda não se sabe se dá para responder pelos avisos do Windows; é o primeiro ponto a investigar.
6. Integração com o Claude Code, pedida pelo dono do projeto: além dos limites, avisos das sessões, interações e visualizações.
   Prontos: os limites (`usage::claude` e `claude_app`; a linha de status só roda no Claude Code do terminal) e os **avisos das sessões** na pilha
   (`core::claude`, `claude_hook` e `claude_told` em `install.rs`, `session` em `app.rs`), ligados em Ajustes > Avisos > Claude Code.
   Pronta também a **lista das sessões abertas**, no painel dos limites de IA (`sessions` em `views/widgets.rs` e `jobs.rs`, `Session` em `core::claude`).
   Prontos também **permitir e negar** no cartão e no painel (`answer` em `app.rs`, `Question` em `platform::util`) e o **uso de contexto** de cada
   sessão. Os limites mostram o quanto já foi usado. Faltam: responder perguntas pela barra e conferir o pedido em uma sessão de terminal
   (lá o hook espera só 45 s, porque não se sabe se a pergunta aparece enquanto ele espera).
7. Nome próprio, ícone e atualizações pelo nosso repositório.
