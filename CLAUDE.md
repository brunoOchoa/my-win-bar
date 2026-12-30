# myBar: guia do projeto

Barra e painéis próprios para Windows 11, em Rust, com base no Smooth 0.6.0 (GPL 3). Responda em português do Brasil, de forma simples.
O programa se chama **myBar** (`myBar.exe`; caixas `mybar-*`). "Smooth" só fica nos créditos, nas licenças, no histórico e em `release::REPO`. Leia `docs/DESIGN.md` antes de mexer no motor e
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
3. A pilha de avisos se abre com um clique; arrastar para o lado dispensa. **Feito no Windows.**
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

## Alt+Tab e temas
- O Alt+Tab é um carrossel sem fundo. A conta dos lugares está em `views/switcher.rs`; quem move as janelas ao vivo é `crates/compose/src/reel.rs`,
  com curvas entregues ao DirectComposition. Só cabe um alvo por cima da janela: enquanto o carrossel existe, `Thumbs` não desenha.
- Teclas simuladas não abrem o nosso Alt+Tab (o gancho as ignora de propósito); para ver na tela, use o teclado.
- No modo de teste (`--try`), o Alt+Tab também é nosso; as outras teclas continuam do Windows.
- Avisos do Claude Code: ele chama `myBar.exe --claude-hook --home <pasta>` (hooks em `~/.claude/settings.json`), que deixa um arquivo em
  `claude-news` e chama a barra com `Call::News`. Só o `PermissionRequest` responde, e só quando
  alguém clica em Permitir ou Negar; sem clique, fica calado e vale a pergunta do próprio Claude, que aparece ao mesmo tempo.
- O aviso de uma sessão abre sozinho o painel de IA só com ela (`tell` em `app.rs`, `State::told`, `told` em `views/widgets.rs`), sem pegar o
  teclado: 30 s quando ela espera, 12 s quando terminou. Se houver outro painel aberto, vira cartão na pilha. Desliga em `alerts.claude_opens`. Com a janela da sessão na frente nada aparece;
  se ela ainda esperar quando o usuário sai dessa janela, o aviso vem nessa hora (`left_waiting`).
- Perguntas (`AskUserQuestion`) também se respondem no painel: o `PermissionRequest` traz as opções (`Ask::questions`), `Picks` guarda a escolha,
  e a resposta vai num arquivo `.answer` em `claude-news` que o hook devolve em `updatedInput.answers`. Escrever texto livre só no Claude.
- A caixa com que o aplicativo Claude termina uma resposta (pergunta e botões) não passa por nenhum hook: é a ferramenta `wrap_up`, que lemos do fim da
  conversa quando vem o `Stop` (`claude::left`, `News::next`). Só se responde no Claude; aqui se vê a pergunta e as opções. Sai da lista no X ou em 1 h.
- Medidas de todos os painéis, em `views/mod.rs`: `PAD` (margem do painel), `TITLE` e `SECTION` (títulos), `GAP` (entre coisas), `INSET` (margem do
  cartão), `BUTTON` e `CONTROL` (alturas), `FIELD` e `CARD` (cantos). Use essas. Ícone no fim de uma linha é `ui.end_button`: o desenho acaba na linha.
- O hook do pedido **continua vivo** quando a resposta vem do aplicativo Claude. Quem mostra que ela veio é a conversa (`claude::settled`,
  linhas `call-started` e `tool_result`, formato não documentado). Comando que não cabe inteiro no cartão não ganha o botão Permitir.
- Contexto da sessão: os tokens da última resposta, lidos do fim da conversa; o tamanho da janela vem dos hooks e fica em `claude-models.json`.
  A porcentagem conta até onde o Claude resume a conversa sozinho (400 mil nos modelos de 1 milhão), como no aplicativo (`claude::room`).
- Os passos do Claude na parte de IA ("Compilando 1:38") vêm da própria conversa: `core/src/trail.rs` (com testes) lê só as linhas novas do arquivo
  (`look_at_trails` em `jobs.rs`), uma vez por segundo e só enquanto uma sessão trabalha (`Tick::Trails`); o desenho e as palavras estão em `views/steps.rs`.
  Se a sessão tem um plano (`update_plan`, `TodoWrite`), o texto é o nome do passo dele (`Trail::task`); senão, a descrição do comando ou só o nome do programa.
  Na barra são duas linhas (`steps::cells`): o passo do plano e a ação; com duas sessões, lado a lado, o nome de cada uma e o que faz; as outras viram "+1".
  Sessões na nuvem não deixam nada neste PC (nem arquivo, nem registro do aplicativo): a barra não as vê.
  A largura não muda de um passo para outro. Vários passos pedidos de uma vez rodam em fila: vale o que tem `call-started`, senão o primeiro. "Commit salvo" e
  "Testes certos" só aparecem quando o fim do comando prova isso (não com `| tail`). Clicar no cartão abre os passos. Desliga em `ai.steps`.
- Limites do Claude: a barra roda `claude -p "/usage"`, que não gasta tokens, e lê `~/.claude.json` (`claude_asks` em `jobs.rs`). No Git Bash,
  esse teste à mão precisa de `MSYS_NO_PATHCONV=1`, senão vira uma mensagem de verdade. O programa tem 300 MB e o antivírus lê tudo a cada vez:
  no máximo a cada 5 min com o painel aberto e a cada 30 min sem ele, e nunca se o aplicativo Claude já anotou números novos.
- Liberar memória (`free_up` em `platform/src/stats.rs`) só mexe em programas grandes, parados e sem janela na tela. Tirar de todos dá um número
  mais bonito, mas o PC engasga depois, ao trazer tudo de volta do disco.
- Sessões abertas: lidas de `~/.claude/sessions/*.json`, a cada 2 s e só com o painel de IA aberto
  ou enquanto uma espera o usuário (`claude_waits`): aí a parte de IA da barra fica da cor de aviso. O aplicativo mantém um processo para
  cada conversa só visitada; `Session::counts` tira essas, as paradas há mais de 1 h e as que o usuário tirou da lista (`Heard::gone`, até
  fazerem algo novo). O clique usa `claude://code/continue?session=local_…`, endereço do aplicativo Claude que não está na documentação:
  pode mudar.
- Temas: Líquido (`Liquid`, vidro transparente e chapado de borda fina), Fumê (`Dark`), Preto (`Black`) e Claro (`Light`). O "como o Windows" saiu.
  O desfoque ao vivo do Windows é forte e não dá para reduzir. Por isso o Líquido tem o seu, na barra e nos painéis: `crates/compose/src/behind.rs`
  junta imagens vivas da área de trabalho e das janelas que estão sob o vidro (`wins::below`), e o borrado é o `blur` da paleta (`Backdrop::Clear`).
  Usa partes do Windows sem documentação; se faltarem, volta ao vidro do Windows (`Backdrop::Live`), que os outros temas ainda usam.
  O dono quer **chapado e reto**: uma cor só, sem brilho, sem degradê e sem distorção nas beiradas (já foi tentado, e ele não gostou). O que diz que é
  vidro é uma linha fina em volta (`rim`; nos cartões, `Ui::edge`). Pinte cartões com `ui.plate` e barras com `ui.tube`.
  O Windows guarda o borrado no tamanho em que o viu primeiro: por isso `Glass::cover` o pede já no tamanho final.
  O Líquido também escurece o claro (`slope`).
- A gota tem de terminar **igual** ao painel parado: cantos exatos (`even` e `snap` em `goo`, com teste) e as cores que cada um tem no fim (`tint` em
  `compose/src/goo.rs`). Nada pode aparecer só depois dela.
- A sombra é oca (`shadow_pixels`): nada de preto por baixo do vidro, senão ele aparece quando o vidro some ou estica.

## Painel de som
- A cor do dispositivo escolhido escorre para o outro (`Pour` em `goo`, `Flow` em `compose/src/goo.rs`), a partir de onde se clicou.
- O que entra, sai ou troca de lugar numa lista é uma peça própria (`Out::pieces`, `views::piece`, `Body::pieces` em `surface.rs`); o nível dela se move
  sozinho. Listas vivas (`views::lives`) mudam de tamanho sem ser refeitas, e o conteúdo fica preso ao topo do vidro (`views::hangs`).
- Enquanto o painel ainda sai como gota, uma lista de outro tamanho espera (`pouring` em `app.rs`), senão a gota é cortada.
- Para ver isso, use dispositivos falsos: nunca troque a saída de som de quem está usando o PC.
- A linha de tempo e de volume é uma só (`Piece::level`, `level_parts` em `ui.rs`, com teste): parada, é lisa e cai em pontos inteiros da tela; com o
  mouse em cima, a gota (`Bead` em `compose/src/parts.rs`, forma em `goo::bead`) sai da ponta da cor (`Body::reach`). Não pinte o trilho à parte.
- No painel rápido, o que muda é peça: a cor de um botão (`Piece::fill`, `Well` em `parts.rs`) escorre do ícone e volta para ele; brilho e volume são a
  mesma linha, grossa (`thick`), com a gota por dentro. O que `views::draw` põe em `pieces` fica por baixo do que é pintado (`Page::settle`).
- Chaves e fileiras de escolha (`Ui::toggle`, `Ui::segments`) são peças por cima do que é pintado (`Piece::over`): a cor escorre da bolinha, e o que está
  escolhido desliza esticado (`Thumb` em `parts.rs`). Vale em todo painel, também nos Ajustes, onde elas somem na borda da rolagem (`soft_whole`).
- A mola de `goo` não aceita amortecimento 1: divide por zero e o filme perde quadros.

## Painel de mídia
- A parte de mídia da barra abre `What::Media` (`views/media.rs`); o relógio abre `What::Home`, que não mostra mais o que toca.
- `platform/src/media.rs` lê o nome, o artista e a capa de **todos** os players (`Player`), e o resto só do principal (`Track`). `Cmd::Pick` troca o principal.
- A capa do que toca **é o fundo do cartão** (`State::ground`): uma peça `under`, nítida, com um preto liso por cima cuja força depende do brilho dela
  (`color::veil`, com teste). O que fica sobre ela é sempre branco (`on_picture`), em todos os temas. Sem capa, o cartão é só tingido, com o ícone do app.
- As capas pequenas são sprites com a chave `art:<app>:<título>`: quando outro player vira o principal, o fundo cresce a partir da pequena (`Piece::out_of`).
- Para ver com outra capa: `myBar.exe --render media saida.png liquid pt scale=2 cover=foto.png`.
- `Act::Front` traz o app para a frente ou o abre; ao contrário de `Act::App`, nunca o minimiza.
- O Windows não entrega fila nem playlists. A fila vem da API do Spotify (`core/src/spotify.rs`, `platform/src/spotify.rs`): cada pessoa cria o seu app lá,
  cola o Client ID em Ajustes → Música e entra pelo navegador (PKCE, sem segredo no código; a volta é `http://127.0.0.1:8377/spotify`).
  A permissão, só de leitura, fica criptografada pelo Windows em `target/dados/spotify.key`. Nunca a mostre nem a registre.
- A fila só é pedida com o painel aberto: ao abrir e quando muda a música, a ordem ou a repetição (`ask_queue`). Nada de relógio.
  Clicar numa música da fila pula até ela (`Cmd::Ahead`), sem usar a API. Se falta altura na tela, a fila encolhe primeiro, porque as capas não rolam.
- As playlists precisam de outra permissão (`playlist-read-private`) e de entrar de novo; ainda não foram feitas.
- Antes de filmar testes na tela, veja se quem usa o PC não está em reunião: o painel de teste aparece para todos.

## Mouse na barra e janela de Ajustes
- A parte sob o mouse **cresce no lugar**, nunca sobe (`Overlay::swell`, contas em `layout::swell` e `room`, com teste). As vizinhas abrem espaço
  (`Glass::nudge`). Enquanto cresce, ela é pintada com o dobro de detalhe (`Page::refine`), senão o texto borra. A gota parte do tamanho visto (`Birth::swell`).
- Os Ajustes e as boas-vindas são janelas (`overlay::moves`): arrastam-se por qualquer lugar vazio (`Grab::Sheet`), param na beira da tela e só
  fecham quando o usuário quer. Copiar algo ou abrir uma página não as fecha; o botão passa a dizer "Copiado" (`State::copied`).

## Win+Tab (Visão de Tarefas)
- Ela cobre tudo, até a nossa barra. Enquanto existe (`wins::overview`, `oversee` em `app.rs`), a barra sai de cena e não relê a lista de janelas, que
  muda à toa. Um painel aberto se fecha nessa hora (menos os Ajustes), senão a barra não sairia. Só volta depois que ela sumiu mesmo, com a animação de entrada; antes, aparecia pronta, de uma vez.
- Para testar, não use `explorer shell:::{3080F90E…}`: dá erro. Veja também se quem usa o PC não está com algo em tela cheia.

## Janelas
- A conta dos lugares está em `core/src/tile.rs` (com testes); mover, conferir e devolver, em `platform/src/wins.rs` (`put`, `settle`, `remember`,
  `put_back`); o que o programa sabe, em `shell/src/desk.rs`; o painel, em `views/desk.rs`; arrastar no mapa, em `input.rs`.
- Os programas mudam de tamanho com atraso: por isso cada janela é olhada de novo três vezes (`LOOKS`). As de administrador ficam onde estão, e as de
  tamanho mínimo grande podem cobrir a vizinha.
- As imagens vivas ficam por cima de tudo que pintamos: só as tem quem não está coberto, e enquanto se arrasta o mapa mostra ícones.
- Levar para outro monitor (`hand_over`): se um dos dois está arrumado, ele é arrumado de novo; senão a janela chega no centro, do mesmo tamanho. Perto
  dos nomes dos monitores, o que se carrega desce para baixo do ponteiro (`Cargo::low`), para não tapar o nome.
- As janelas vão animadas sem que os programas se redesenhem a cada passo (assim travava): as de verdade vão direto ao lugar, por baixo de uma janela nossa
  (`compose/src/stage.rs`, `Play` em `shell/src/desk.rs`) que mostra imagens vivas de tudo; só essas imagens deslizam, e quem as move é o compositor. Até
  150 ms cada imagem mostra só a parte que já tinha desenho; depois entra a nova por cima. No fim o palco some em 90 ms. O vidro mostra o palco (`Overlay::over`).
- O mapa do painel não se anima: redesenhá-lo a cada passo era o que mais gastava.
- Com `MYBAR_TEST` só se arrumam janelas com `mybar-test` no título. Teste assim, nunca com as janelas de quem está usando o PC.
- Ferramentas de captura de tela não contam como tela cheia (`fullscreen`), senão a barra sai durante o print.

## Status do Teams
- O Teams entrega ao Windows as opções do menu do seu ícone; nós as lemos do arquivo da lista (`CustomDestinations`) e as chamamos com os mesmos
  argumentos (`--set-presence-to-busy`). O formato não é documentado: se mudar, as opções somem do menu. Nunca mude o status do usuário em testes.
- O status de agora só existe como desenho no ícone da bandeja (`Presence::on_icon`, pelas cores). Com novidade, o Teams põe um sininho vermelho no lugar:
  aí o status não se sabe, e nós mostramos o sininho também.

## Capa do que toca
- O Stremio não entrega a capa. Pelo nome, `jobs::poster` a busca em `v3-cinemeta.strem.io` (só para o Stremio; desliga em `feeds.posters`).

## Regras
- A barra do Windows sempre tem de voltar. Durante o trabalho, use `--try` (é o que `testar.cmd` faz).
  `usar.cmd` abre no modo completo, sem `--try`: esconde a do Windows, reserva o espaço e assume as teclas.
- Para abrir a barra de quem usa o PC, passe pelo Explorer (`explorer.exe atalho.lnk`): o que o aplicativo Claude abre direto morre quando ele se atualiza.
- Nada roda quando nada acontece; quem move é o compositor. Lógica sem Windows fica em `core` ou `goo`, com teste.
- Antes de enviar: `cargo fmt --all`, `cargo clippy --workspace --all-targets` e `cargo test --workspace`.
- As atualizações automáticas estão desligadas: `release::REPO` ainda aponta para o Smooth, e ele só aceita um arquivo `myBar.exe`, que lá não existe.
- Mantenha a licença GPL 3 e o crédito ao Smooth. Não copie código, imagens nem textos do Refract, que é pago e serviu só de inspiração.
