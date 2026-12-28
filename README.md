# Barra (nome provisório)

Uma barra para Windows 11 feita de partes separadas e arredondadas. Os painéis saem delas como gotas de vidro.
A ideia é deixar o Windows mais fácil e rápido no dia a dia.

> **Em desenvolvimento.** O programa ainda se chama `smooth` e tem o visual do projeto em que se baseia.

- **Continuar o desenvolvimento:** [docs/CONTINUAR.md](docs/CONTINUAR.md)
- **Decisões do projeto:** [CLAUDE.md](CLAUDE.md)
- **Protótipo no navegador:** abra `design/prototipo/index.html` no Chrome ou no Edge ([vídeo](design/prototipo/demonstracao.mp4))
- **Como o motor funciona:** [docs/DESIGN.md](docs/DESIGN.md)

![Protótipo no visual Fumê](design/conceitos/2-visuais-1-fume.webp)

## Experimentar

Precisa do Windows 11 de 64 bits, do [Rust](https://rustup.rs) e das ferramentas de C++ do Visual Studio. Depois, abra `testar.cmd`.
A barra aparece ao lado da do Windows, sem escondê-la. `usar.cmd` abre no lugar dela. `fechar.cmd` encerra e traz a do Windows de volta.

## Origem e licença

Baseado no [Smooth](https://github.com/fursonek/smooth), de fursonek e colaboradores ([README original](docs/SMOOTH.md)), a partir da versão 0.6.0,
com mudanças feitas desde 27 de dezembro de 2026. O histórico original está preservado neste repositório.

O programa é software livre sob a [GNU GPL, versão 3](LICENSE). Os módulos `motion`, `shapes`, `compose` e `goo` também podem ser usados sob MIT ou Apache 2.0.
Projeto independente, sem ligação com a Microsoft nem com os autores do Smooth.
