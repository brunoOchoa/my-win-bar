# Barra: guia do projeto

Barra e painéis próprios para Windows 11, em Rust, com base no Smooth 0.6.0 (GPL 3). Responda em português do Brasil, de forma simples.
O nome "Barra" é provisório; o executável ainda se chama `smooth.exe`. Leia `docs/DESIGN.md` antes de mexer no motor e
`docs/CONTINUAR.md` para saber o que vem agora.

## O que o produto deve ser
- Windows mais fácil e rápido no dia a dia, com identidade própria. Começar pelo básico e crescer.
- Funções: Alt+Tab, menu Iniciar, mídia, abrir apps, navegador de pastas e arquivos mais fácil (com bandeja), painel de métricas e
  respostas rápidas do Teams e do WhatsApp.
- A barra é feita de partes separadas, bem arredondadas, que se reorganizam segurando e arrastando. Tudo pequeno.
- Vidro líquido. Visual de trabalho: **Fumê** (`design/conceitos/2-visuais-1-fume.webp`). Foi recomendado, e o dono do projeto seguiu com ele sem escolher formalmente.
- O protótipo em `design/prototipo` é a referência de aparência, tamanho e movimento.

## Descartado
- E-mail.
- O conceito "Fio" (uma linha ligando tudo).

## As animações de referência
1. Todo painel nasce como gota da sua parte da barra e volta para ela. **Feito no Windows.**
2. A busca solta filtros: Tudo, Apps, Arquivos, Ajustes. Clique ou Tab. **Feito no Windows.**
3. A pilha de avisos se abre com um clique; arrastar para o lado dispensa.
4. Os ajustes rápidos crescem a partir do ícone.
5. Uma faixa diagonal de luz troca o tema claro e escuro.
6. A capa da música sai da barra e vira o tocador.
7. Ideia nossa: ao arrastar, as partes da barra grudam e se soltam das vizinhas. **Feito no Windows.**

## Onde está a gota
- `crates/goo`: a matemática, sem Windows. `outline` junta retângulos arredondados numa só linha; `Birth` é o movimento; `Birth::film` faz
  quadros com sempre duas peças de 160 pontos, porque o compositor só mistura caminhos de mesma estrutura.
- `crates/compose/src/goo.rs`: entrega o filme ao compositor (`PathKeyFrameAnimation`). O programa não redesenha quadros.
- `Glass::drip`, `Glass::drain` e `Glass::dry` em `crates/compose/src/glass.rs`: sair, voltar e parar.
- `crates/shell/src/overlay.rs`, em `refresh`: escolhe a parte da barra de onde o painel sai (`born`).
- Os tempos vêm de `Motion::drip`. No estilo calmo, a gota não aparece.
- Painéis flutuantes (`floating_panels`) são o padrão aqui; no Smooth, não.

## Regras
- A barra do Windows sempre tem de voltar. Durante o trabalho, use `--try` (é o que `testar.cmd` faz).
- Nada roda quando nada acontece; quem move é o compositor. Lógica sem Windows fica em `core` ou `goo`, com teste.
- Antes de enviar: `cargo fmt --all`, `cargo clippy --workspace --all-targets` e `cargo test --workspace`.
- As atualizações automáticas estão desligadas: `release::REPO` ainda aponta para o Smooth, e o botão de procurar versão instalaria o original.
- Mantenha a licença GPL 3 e o crédito ao Smooth. Não copie código, imagens nem textos do Refract, que é pago e serviu só de inspiração.
