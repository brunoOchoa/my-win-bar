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
- O pacote testado no PC foi compilado no Linux (alvo `windows-gnu`). O do GitHub e o de `testar.cmd` usam o MSVC e ainda não foram abertos em um PC.

## Detalhes a corrigir
- [ ] (anotar aqui o que foi visto no teste)

## Depois
1. Visual Fumê: cores, tamanhos menores, bordas mais redondas.
2. As partes da barra grudam e se soltam ao arrastar.
3. Filtros da busca, pilha de avisos, capa da música e faixa de luz do tema.
4. Navegador de arquivos com bandeja.
5. Respostas rápidas do Teams e do WhatsApp. Ainda não se sabe se dá para responder pelos avisos do Windows; é o primeiro ponto a investigar.
6. Nome próprio, ícone e atualizações pelo nosso repositório.
