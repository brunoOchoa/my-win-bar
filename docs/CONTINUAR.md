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
- Para fechar uma cópia aberta com dois cliques em `smooth.exe`, use `smooth.exe --quit`; `fechar.cmd` só encerra a de teste.

## Detalhes a corrigir
- [x] A sombra do painel só aparecia no fim da gota. Agora corre junto, na ida e na volta (`Birth::at`, campo `shadow`).
- [x] Escolher em quais monitores a barra aparece: Ajustes > Barra (`Bar::on_screens` e `Bar::flip_screen` em `crates/core/src/config.rs`).
  No modo completo, a barra do Windows some de todos os monitores, também dos que ficaram sem a nossa.

## Depois
1. ~~Visual Fumê: cores, tamanhos menores, bordas mais redondas.~~ Feito. As cores estão em `Palette::new` (`crates/shapes/src/color.rs`), os cantos em
   `views::radius` e as medidas da barra no começo de `views/bar.rs`. Ficou de fora a fonte do protótipo (`design/prototipo/fonts`).
2. ~~As partes da barra grudam e se soltam ao arrastar.~~ Feito: `Cling` em `crates/goo`, `Pool` em `crates/compose/src/goo.rs` e `stick`/`pour` em
   `crates/shell/src/overlay.rs`. É o único lugar em que o programa redesenha quadros, e só enquanto se arrasta.
3. Pilha de avisos, capa da música e faixa de luz do tema. (Os filtros da busca estão prontos: `Scope` em `core::search`, `Bud` em `goo`, `Buds` em `compose`.)
4. Navegador de arquivos com bandeja.
5. Respostas rápidas do Teams e do WhatsApp. Ainda não se sabe se dá para responder pelos avisos do Windows; é o primeiro ponto a investigar.
6. Nome próprio, ícone e atualizações pelo nosso repositório.
