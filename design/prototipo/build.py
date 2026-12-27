import base64,re
s=open('base.html',encoding='utf-8').read()
css,js=s.split('</style><body><script>') if '</style><body><script>' in s else s.split('</style>',1)
js=js.replace('<body><script>','').strip()
css=css.split('<style>',1)[1]
f=base64.b64encode(open('fonts/h.woff2','rb').read()).decode()
css=css.replace('url(fonts/h.woff2)','url(data:font/woff2;base64,'+f+')')
css=re.sub(r'@font-face\{font-family:M[^}]*\}','',css)
css=re.sub(r'^\.(leve|cristal|tec)\b.*$','',css,flags=re.M)
lib=js[:js.index('let H=wall;')]
lib=re.sub(r"const W=.*?;document\.body\.className=W;const S=[^;]*;","const W='fume';document.body.className=W;",lib,count=1)
lib=lib[:lib.index('const barra=')]
rest=js[js.index('let H=wall;')+len('let H=wall;'):js.index("document.body.insertAdjacentHTML('beforeend',H)")]
rest=re.sub(r"if\(S=='[36]'\)\{.*?(?=\nif\(S==|\Z)","",rest,flags=re.S)
for a,b in [('border-radius:16px','border-radius:99px'),('border-radius:15px','border-radius:99px'),('border-radius:14px','border-radius:99px'),('border-radius:22px;padding:10px 10px 12px','border-radius:34px;padding:12px 12px 14px'),('Segunda, 28 de dezembro','<span class=data></span>'),('>14:32<',' class=hora><')]: rest=rest.replace(a,b)
rest=rest.replace('z*.27','z*.36')
lib=lib.replace('<svg viewBox="0 0 100 100"','<svg class=cp viewBox="0 0 100 100"');rest=rest.replace('Luz de Fora','<span class=tm></span>').replace('viewBox="0 0 100 100"','class=cp viewBox="0 0 100 100"')
lib+=open('dia.js',encoding='utf-8').read()
lib=lib.replace('${z*.27}','${z*.36}')
open('index.html','w',encoding='utf-8').write('''<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Protótipo da barra</title><style>'''+css+open('app.css',encoding='utf-8').read()+'''</style></head><body><div id=stage></div><script>
'''+lib+'''
function cena(S){let H='',D=null;const win=()=>'',barra=()=>'',panel=(x,y,w,h,inn)=>{D={w,inn};return''};
'''+rest+'''
return D}
'''+open('app.js',encoding='utf-8').read().replace('// barra: cada parte',open('motor.js',encoding='utf-8').read()+'// barra: cada parte',1)+'</script></body></html>')
