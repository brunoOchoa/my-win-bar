# Barra (nome provisório)

Uma barra para o Windows 11 no lugar da barra de tarefas. Ela é feita de partes separadas e arredondadas,
e os painéis saem delas como gotas de vidro.

![A barra](docs/images/barra.webp)

| Janelas | Ajustes rápidos | Claude Code |
|:---:|:---:|:---:|
| ![Mapa das janelas abertas e as formas de arrumá-las](docs/images/janelas.webp) | ![Wi-Fi, som, brilho e atalhos](docs/images/ajustes.webp) | ![Limites de uso e sessões abertas](docs/images/claude.webp) |

> **Em desenvolvimento.** O programa ainda se chama `smooth`, o nome do projeto em que se baseia.

## O que ela faz

- **Menu Iniciar e busca** de aplicativos, arquivos e ajustes, com filtros.
- **Alt+Tab** em carrossel, com as janelas ao vivo.
- **Arrumar as janelas** de cada monitor com um clique, trocar de lugar arrastando e desfazer.
- **Música** com a capa, avisos em pilha, calendário, tarefas, timer e o que você copiou.
- **Volume de cada aplicativo**, brilho, Wi-Fi, Bluetooth e status do Teams.
- **Memória, processador, disco e rede** na barra, com um botão para liberar memória.
- **Claude Code:** limites de uso, sessões abertas e avisos, com permitir, negar e responder pela barra.

## Instalar

Precisa do Windows 11 de 64 bits. Escolha um dos dois jeitos.

### Com o Claude Code

Abra o [Claude Code](https://claude.com/claude-code) em uma pasta vazia e cole:

```text
Instale a barra de https://github.com/brunoOchoa/my-win-bar neste PC com Windows 11.
1. Veja se tenho o Git, o Rust e as ferramentas de C++ do Visual Studio. Instale com o winget só o que faltar.
2. Clone o repositório e leia o README.md e o CLAUDE.md.
3. Rode testar.cmd, que compila e abre a barra ao lado da do Windows, e me pergunte se ela apareceu.
4. Só depois que eu confirmar, rode usar.cmd, que a coloca no lugar da barra do Windows.
Se algo falhar, corrija e explique de forma simples. Para voltar ao normal, use fechar.cmd.
```

### Na mão

1. No Terminal, instale o que falta (uma vez só). Depois, feche e abra o Terminal.

   ```powershell
   winget install Git.Git
   winget install Rustlang.Rustup
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```

2. Baixe o projeto e abra a pasta:

   ```powershell
   git clone https://github.com/brunoOchoa/my-win-bar.git
   explorer my-win-bar
   ```

3. Dê dois cliques em **`testar.cmd`**. A primeira vez demora alguns minutos, porque compila tudo.

## Usar

| Arquivo | O que faz |
|---|---|
| `testar.cmd` | Abre ao lado da barra do Windows, sem escondê-la. Só o Alt+Tab passa a ser o nosso. |
| `usar.cmd` | Abre no lugar da barra do Windows e assume os atalhos. |
| `fechar.cmd` | Fecha e traz a barra do Windows de volta. |

A barra do Windows também volta sozinha se o programa cair. Se um dia ela não voltar, abra `fechar.cmd`.

**Atualizar:** rode `git pull` na pasta e abra `usar.cmd` de novo.

**Remover:** desligue *Iniciar com o Windows* e os avisos do Claude Code nas configurações, abra `fechar.cmd` e apague a pasta.

### Atalhos

| Teclas | |
|---|---|
| <kbd>Win</kbd> | Menu Iniciar e busca |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | trocar de janela |
| <kbd>Win</kbd>+<kbd>1</kbd> a <kbd>9</kbd> | abrir o aplicativo daquela posição |
| <kbd>Win</kbd>+<kbd>A</kbd> | ajustes rápidos |
| <kbd>Win</kbd>+<kbd>N</kbd> | notificações |
| <kbd>Win</kbd>+<kbd>V</kbd> | o que você copiou |
| <kbd>Ctrl</kbd>+<kbd>Win</kbd>+<kbd>V</kbd> | volume de cada aplicativo |
| <kbd>Ctrl</kbd>+<kbd>Win</kbd>+<kbd>G</kbd> | arrumar as janelas; de novo, muda o desenho |
| <kbd>Ctrl</kbd>+<kbd>Win</kbd>+<kbd>Z</kbd> | desfazer a arrumação |

Segure e arraste uma parte da barra para mudá-la de lugar. O botão direito mostra as opções dos aplicativos, das janelas e da barra.

## Configurar

Abra os ajustes rápidos (<kbd>Win</kbd>+<kbd>A</kbd>) e clique na engrenagem. O principal:

| Para | Vá em |
|---|---|
| Mudar o tema: Líquido, Fumê, Preto ou Claro | Aparência |
| Escolher os monitores, o lado da tela e as partes da barra | Barra |
| Abrir junto com o Windows | Geral |
| Receber os avisos do Claude Code | Notificações |
| Devolver um atalho ao Windows | Atalhos |
| Escolher a cidade do clima e as contas | Clima e contas |
| Mostrar a fila do Spotify | Música |

### Fila do Spotify

Precisa do Spotify Premium, e cada pessoa usa o próprio cadastro, que é gratuito:

1. Em **Ajustes → Música**, clique em **Abrir** e crie um app na página do Spotify. Marque **Web API**.
2. Copie o endereço que a barra mostra e cole em **Redirect URI**.
3. Copie o **Client ID** do app e cole na barra. O *Client Secret* não é usado: não o cole em lugar nenhum.
4. Clique em **Conectar** e permita no navegador.

A barra só pode olhar o que toca. A permissão fica criptografada no seu PC, e **Desconectar** a apaga.

As configurações ficam em `target\dados`, dentro da pasta do projeto. **`cargo clean` apaga essa pasta**, com o programa junto.

## Desenvolver

- [CLAUDE.md](CLAUDE.md): decisões do projeto e onde está cada coisa.
- [docs/CONTINUAR.md](docs/CONTINUAR.md): o que está pronto e o que vem agora.
- [docs/DESIGN.md](docs/DESIGN.md): como o motor funciona.
- `design/prototipo/index.html`: o protótipo, que abre no navegador ([vídeo](design/prototipo/demonstracao.mp4)).

Antes de enviar mudanças:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

## Origem e licença

Baseado no [Smooth](https://github.com/fursonek/smooth), de fursonek e colaboradores ([README original](docs/SMOOTH.md)), a partir da versão 0.6.0,
com mudanças feitas desde 27 de dezembro de 2026. O histórico original está preservado neste repositório.

O programa é software livre sob a [GNU GPL, versão 3](LICENSE). Os módulos `motion`, `shapes`, `compose` e `goo` também podem ser usados sob MIT ou Apache 2.0.
Projeto independente, sem ligação com a Microsoft, a Anthropic nem os autores do Smooth.
