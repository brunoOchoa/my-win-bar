"""Refaz as imagens do README, com dados de exemplo. Precisa do Python com o Pillow.

    cargo build -p smooth-shell
    python docs/telas.py
"""
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

RAIZ = Path(__file__).resolve().parent.parent
FOTOS = RAIZ / "docs" / "images"
TELAS = {
    "inicio": "home",
    "musica": "media-queue",
    "ajustes": "quick",
    "volume": "mixer",
    "janelas": "desk",
    "claude": "steps",
    "claude-permitir": "told-ask",
    "claude-responder": "told-pick",
    "iniciar": "start",
    "busca": "search",
    "copiados": "clips",
    "captura": "shot",
    "clima": "weather",
    "teams": "menu-teams",
    "aplicativo": "menu",
    "configuracoes": "settings-look",
}
TEMAS = {"tema-liquido": "liquid", "tema-fume": "smoke", "tema-preto": "black", "tema-claro": "light"}


def desenhar(tela, tema="liquid"):
    with tempfile.TemporaryDirectory() as pasta:
        png = Path(pasta) / "tela.png"
        programa = RAIZ / "target" / "debug" / "smooth.exe"
        subprocess.run([programa, "--render", tela, png, tema, "pt", "scale=2", f"wall={FOTOS / 'fundo.jpg'}", "accent=#7aa2f7"], check=True, stderr=subprocess.DEVNULL)
        return Image.open(png).convert("RGB")


def guardar(imagem, nome, largura):
    imagem.thumbnail((largura, 4000), Image.LANCZOS)
    imagem.save(FOTOS / f"{nome}.webp", quality=88, method=6)


def letra(tamanho, forte=False):
    return ImageFont.truetype("C:/Windows/Fonts/" + ("seguisb.ttf" if forte else "segoeui.ttf"), tamanho)


def janela(l, a, titulo, fundo, tinta):
    """Uma janela inventada. No Alt+Tab de verdade, são as janelas abertas, ao vivo."""
    i = Image.new("RGB", (l, a), fundo)
    d = ImageDraw.Draw(i)
    d.text((28, 18), titulo, font=letra(22), fill=tinta)
    for n, x in enumerate((l - 150, l - 95, l - 40)):
        if n == 0:
            d.line((x, 34, x + 16, 34), fill=tinta, width=2)
        elif n == 1:
            d.rectangle((x, 26, x + 15, 41), outline=tinta, width=2)
        else:
            d.line((x, 26, x + 15, 41), fill=tinta, width=2)
            d.line((x + 15, 26, x, 41), fill=tinta, width=2)
    return i, d


def calculadora():
    i, d = janela(1120, 700, "Calculator", "#20232e", "#e8eaf2")
    d.text((1084, 190), "1.284", font=letra(96, True), fill="#ffffff", anchor="rs")
    teclas = ["2ⁿ", "√", "(", "7", "8", "9", "÷", "π", "x²", ")", "4", "5", "6", "×", "sin", "xʸ", "%", "1", "2", "3", "−", "cos", "log", "C", "0", ",", "=", "+"]
    for n, t in enumerate(teclas):
        x, y = 28 + n % 7 * 153, 222 + n // 7 * 114
        cor = "#7aa2f7" if t == "=" else "#3a3f50" if n % 7 in (3, 4, 5) else "#2c303e"
        d.rounded_rectangle((x, y, x + 143, y + 104), 14, fill=cor)
        d.text((x + 71, y + 52), t, font=letra(34, True), fill="#10131c" if t == "=" else "#e8eaf2", anchor="mm")
    return i


def terminal():
    i, d = janela(1120, 700, "Terminal", "#0d1018", "#c9d1e5")
    linhas = [("> cargo test --workspace", "#e8eaf2"), ("   Compiling harbour v0.3.0", "#7bd88f"), ("    Finished in 12.4s", "#7bd88f"), ("test tides::come_and_go ... ok", "#9aa5c0"), ("test pier::is_long_enough ... ok", "#9aa5c0"), ("test result: ok. 48 passed", "#7bd88f"), ("> ", "#e8eaf2")]
    fonte = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 32)
    for n, (t, cor) in enumerate(linhas):
        d.text((32, 90 + n * 56), t, font=fonte, fill=cor)
    return i


def notas():
    i, d = janela(1120, 700, "Notes", "#f6f1e6", "#3b3a36")
    d.text((60, 100), "Harbour", font=letra(58, True), fill="#2b2a27")
    for n, l in enumerate((880, 960, 620, 0, 920, 840, 940, 420)):
        if l:
            d.rounded_rectangle((60, 214 + n * 54, 60 + l, 230 + n * 54), 8, fill="#cfc7b6")
    return i


def fotos():
    i, _ = janela(1120, 700, "Photos", "#171a24", "#e8eaf2")
    foto = Image.open(FOTOS / "fundo.jpg").rotate(180).resize((1072, 603))
    i.paste(foto, (24, 72))
    return i


def pastas():
    i, d = janela(1120, 700, "Explorer", "#1c2130", "#e8eaf2")
    for n in range(12):
        x, y = 70 + n % 4 * 262, 110 + n // 4 * 190
        d.rounded_rectangle((x, y, x + 74, y + 50), 10, fill="#d99a2b")
        d.rounded_rectangle((x, y + 16, x + 150, y + 112), 12, fill="#ffc64d")
        d.rounded_rectangle((x, y + 130, x + 110, y + 140), 5, fill="#4a5268")
    return i


def alt_tab():
    """O carrossel é feito na hora com as janelas vivas; aqui, os lugares e tamanhos são os de `views/switcher.rs`."""
    l, a = 2800, 1130
    cena = Image.open(FOTOS / "fundo.jpg").convert("RGB").resize((l, 1575)).crop((0, 110, l, 110 + a))
    for passo, feita in ((-2, fotos), (2, pastas), (-1, terminal), (1, notas), (0, calculadora)):
        fora, escala, escuro = {0: (0, 1, 0), 1: (0.62, 0.74, 0.3), 2: (0.87, 0.57, 0.5)}[abs(passo)]
        j = feita()
        j = Image.blend(j, Image.new("RGB", j.size, "black"), escuro).resize((int(1120 * escala), int(700 * escala)), Image.LANCZOS)
        x, y = int(l / 2 + (1 if passo > 0 else -1) * fora * 1120 - j.width / 2), int(480 - j.height / 2)
        forma = Image.new("L", j.size, 0)
        ImageDraw.Draw(forma).rounded_rectangle((0, 0, j.width - 1, j.height - 1), int(26 * escala), fill=255)
        sombra = Image.new("L", cena.size, 0)
        sombra.paste(forma.point(lambda v: v // 2), (x, y + 16))
        cena.paste("black", (0, 0), sombra.filter(ImageFilter.GaussianBlur(28)))
        cena.paste(j, (x, y), forma)
    nome = desenhar("switcher").crop((80, 80, 460, 196))
    forma = Image.new("L", (nome.width * 4, nome.height * 4), 0)
    ImageDraw.Draw(forma).rounded_rectangle((0, 0, forma.width - 1, forma.height - 1), 4 * RAIO, fill=255)
    cena.paste(nome, ((l - nome.width) // 2, 900), forma.resize(nome.size, Image.LANCZOS))
    return cena


RAIO = 58  # O nome da janela, em pílula.

for nome, tela in TELAS.items():
    guardar(desenhar(tela), nome, 1500 if nome in ("busca", "copiados", "configuracoes") else 900)
for nome, tema in TEMAS.items():
    guardar(desenhar("quick", tema), nome, 500)
guardar(alt_tab(), "alt-tab", 1600)
# A barra inteira ficaria pequena demais: vai em duas linhas.
barra, corte = desenhar("bar"), 1896
linhas = [barra.crop((20, 138, corte, 258)), barra.crop((corte, 138, barra.width - 20, 258))]
duas = Image.new("RGB", (max(l.width for l in linhas), 240))
for n, linha in enumerate(linhas):
    # O fundo da ponta segue até o fim da linha mais larga.
    ponta = linha.crop((linha.width - 2, 0, linha.width, 120)).resize((duas.width, 120))
    duas.paste(ponta, (0, n * 120))
    duas.paste(linha, (0, n * 120))
guardar(duas, "barra", 1900)
