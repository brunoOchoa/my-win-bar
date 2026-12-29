"""Refaz as imagens do README, com dados de exemplo. Precisa do Python com o Pillow.

    cargo build -p smooth-shell
    python docs/telas.py
"""
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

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


for nome, tela in TELAS.items():
    guardar(desenhar(tela), nome, 1500 if nome in ("busca", "copiados", "configuracoes") else 900)
for nome, tema in TEMAS.items():
    guardar(desenhar("quick", tema), nome, 500)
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
