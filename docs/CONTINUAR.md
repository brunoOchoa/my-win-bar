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
- Foi compilada no Linux com o alvo `x86_64-pc-windows-gnu`. No Windows, o alvo normal é o MSVC, que até agora só foi verificado com `cargo check` e `clippy`.
- Os testes de `core`, `goo`, `motion` e `shapes` passam. Os que precisam do Windows ainda não foram executados.

## Detalhes a corrigir
- [ ] (anotar aqui o que foi visto no teste)

## Depois
1. Visual Fumê: cores, tamanhos menores, bordas mais redondas.
2. As partes da barra grudam e se soltam ao arrastar.
3. Filtros da busca, pilha de avisos, capa da música e faixa de luz do tema.
4. Navegador de arquivos com bandeja.
5. Respostas rápidas do Teams e do WhatsApp. Ainda não se sabe se dá para responder pelos avisos do Windows; é o primeiro ponto a investigar.
6. Nome próprio, ícone e atualizações pelo nosso repositório.
