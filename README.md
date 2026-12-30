# myBar

Uma barra para o Windows 11 no lugar da barra de tarefas. Ela é feita de partes separadas e arredondadas,
e os painéis saem delas como gotas de vidro.

![A barra, em duas linhas para caber aqui](docs/images/barra.webp)

> **Versão 1.1.0.** Veja as [novidades e o histórico](CHANGELOG.md). Baseado no [Smooth](#origem-e-licença).

[O que ela faz](#o-que-ela-faz) · [Instalar](#instalar) · [Usar](#usar) · [Configurar](#configurar) · [Desenvolver](#desenvolver)

## O que ela faz

Clique em uma parte da barra e o cartão dela se abre. As imagens usam dados de exemplo.

### No dia a dia

| **Início** | **Música** |
|:---:|:---:|
| ![Hora, timer, itens guardados e calendário](docs/images/inicio.webp) | ![Capa, controles, fila do Spotify e outros players](docs/images/musica.webp) |
| Clique no relógio. Timer, tarefas, notificações, o que você guardou e a agenda do dia. | O que toca, com capa e controles. Mostra os outros players e a fila do Spotify; clique em uma música para pular até ela. |

| **Ajustes rápidos** | **Volume de cada aplicativo** |
|:---:|:---:|
| ![Wi-Fi, Bluetooth, som, energia, brilho e atalhos](docs/images/ajustes.webp) | ![Um controle de volume para cada aplicativo](docs/images/volume.webp) |
| Wi-Fi, Bluetooth, som, energia, brilho e atalhos em um lugar só. | Clique na seta ao lado do volume. Baixe um aplicativo sem mexer nos outros. |

| **Clima** | **Captura de tela** |
|:---:|:---:|
| ![Temperatura de agora, das próximas horas e dos próximos dias](docs/images/clima.webp) | ![A captura pronta para arrastar](docs/images/captura.webp) |
| Agora, as próximas horas e os próximos dias da sua cidade. | Depois de capturar, arraste a imagem direto para uma conversa, ou edite, guarde e apague. |

### Abrir e achar

| **Menu Iniciar** | **Busca** |
|:---:|:---:|
| ![Aplicativos fixados, recentes e todos](docs/images/iniciar.webp) | ![Resultados da busca com os filtros](docs/images/busca.webp) |
| Tecla <kbd>Win</kbd>. Fixados, arquivos recentes e todos os aplicativos. | Comece a digitar. <kbd>Tab</kbd> filtra por aplicativos, arquivos ou configurações. |

### O que você copiou

<kbd>Win</kbd>+<kbd>V</kbd>. Textos, links, cores, imagens e arquivos, com busca e prévia. Fixe o que usa sempre.

![Textos, imagens e arquivos copiados](docs/images/copiados.webp)

### Alt+Tab

Um carrossel com as janelas ao vivo. Segure <kbd>Alt</kbd>, aperte <kbd>Tab</kbd> para girar e solte para escolher. Digite para filtrar.

![Carrossel com a janela escolhida na frente e as outras dos lados](docs/images/alt-tab.webp)

### Janelas e aplicativos

| **Arrumar as janelas** | **Opções do aplicativo** | **Status do Teams** |
|:---:|:---:|:---:|
| ![Mapa das janelas abertas e as formas de arrumá-las](docs/images/janelas.webp) | ![Menu do botão direito em um aplicativo](docs/images/aplicativo.webp) | ![Menu com os status do Teams](docs/images/teams.webp) |
| Escolha um desenho e tudo vai para o lugar. Arraste no mapa para trocar duas janelas ou levar a outro monitor. **Desfazer** devolve como estava. | Botão direito no ícone: nova janela, fixar, trocar o ícone, fechar tudo. | Botão direito no ícone do Teams: mude o status sem abrir o programa. |

### Claude Code

A barra mostra o que o [Claude Code](https://claude.com/claude-code) está fazendo, passo a passo, e avisa quando ele termina ou precisa de você.

| **Limites e sessões** | **Permitir** | **Responder** |
|:---:|:---:|:---:|
| ![Limites de uso, sessões abertas e os passos de cada uma](docs/images/claude.webp) | ![Pedido de permissão com Negar e Permitir](docs/images/claude-permitir.webp) | ![Pergunta do Claude com as opções](docs/images/claude-responder.webp) |
| Quanto você já usou, as sessões abertas e os passos de cada uma. | Veja o comando e permita ou negue pela barra. | Escolha a resposta de uma pergunta sem trocar de janela. |

### Na própria barra

- **Memória, processador, disco e rede**, sempre à vista. O cartão da memória tem um botão para liberá-la.
- **WhatsApp e Teams:** veja quem espera resposta e responda dali mesmo. O do Teams vem desligado; ligue em Ajustes → Mensagens.
- **Códigos de acesso** que chegam nas notificações, prontos para copiar.
- **Contribuições no GitHub** dos últimos dias.
- Segure e arraste uma parte para mudá-la de lugar. Escolha quais aparecem e em quais monitores.

### Temas

| **Líquido** | **Fumê** | **Preto** | **Claro** |
|:---:|:---:|:---:|:---:|
| ![Ajustes rápidos no tema Líquido](docs/images/tema-liquido.webp) | ![Ajustes rápidos no tema Fumê](docs/images/tema-fume.webp) | ![Ajustes rápidos no tema Preto](docs/images/tema-preto.webp) | ![Ajustes rápidos no tema Claro](docs/images/tema-claro.webp) |

## Instalar

Precisa do Windows 11 de 64 bits. Escolha um dos três jeitos.

### Pronto para usar

1. Baixe o `myBar.exe` da [versão mais nova](https://github.com/brunoOchoa/my-win-bar/releases/latest).
2. Dê dois cliques nele. A barra abre no lugar da do Windows. O programa não tem assinatura paga, então o Windows pode avisar que não o
   conhece.
3. Para fechar, abra **Ajustes → Sobre → Sair**. A barra do Windows volta na hora.

A barra avisa quando sai uma versão nova e só a instala se você clicar em **Atualizar agora**. Quem tem a 1.0.0 precisa sair da barra e
trocar o arquivo à mão uma vez. As suas configurações ficam em `%LOCALAPPDATA%\myBar`.
Os outros dois jeitos compilam o programa no seu PC.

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

Estes arquivos são para quem baixou o projeto e o compila.

**Atualizar:** rode `git pull` na pasta e abra `usar.cmd` de novo. Se você atualizar pelo aviso da barra, rode o `git pull` também: sem ele,
o próximo `usar.cmd` volta à versão da pasta.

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

Abra os ajustes rápidos (<kbd>Win</kbd>+<kbd>A</kbd>) e clique na engrenagem. A janela pode ser arrastada para onde não atrapalhe.

![Janela de configurações, na página Aparência](docs/images/configuracoes.webp)

O principal:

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

Para quem compila, as configurações ficam em `target\dados`, dentro da pasta do projeto. **`cargo clean` apaga essa pasta**, com o programa junto.

## Desenvolver

- [CLAUDE.md](CLAUDE.md): decisões do projeto e onde está cada coisa.
- [docs/CONTINUAR.md](docs/CONTINUAR.md): o que está pronto e o que vem agora.
- [docs/DESIGN.md](docs/DESIGN.md): como o motor funciona.
- `design/prototipo/index.html`: o protótipo, que abre no navegador ([vídeo](design/prototipo/demonstracao.mp4)).

As imagens desta página são desenhadas pelo próprio programa. Para refazê-las, compile e rode `python docs/telas.py`.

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
