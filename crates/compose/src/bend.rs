//! What is behind clear glass, bent as poured glass bends it, see `mybar_goo::lens`. All of it is in the hands of the compositor: a
//! picture cut into strips, blurred twice, a lot for the middle and a little for the edge. It follows the glass by itself.
use crate::effect::Effect;
use crate::gfx::Gfx;
use mybar_goo::lens::Lens;
use windows::core::*;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The blur at the edge, as a part of that in the middle.
const EDGE: f32 = 0.3;

/// The two pictures. The visuals they are taken from are in no tree and have to be kept.
pub(crate) struct Bent {
    pub inside: CompositionSurfaceBrush,
    pub edge: CompositionSurfaceBrush,
    /// The size of its corners.
    pub corner: f32,
    _of: Vec<Visual>,
}

/// `g` makes a formula in which `g` is the shape of the glass. `lens` is for the size it rests in, `room` for the largest it gets.
pub(crate) fn bend(gfx: &Gfx, all: &Visual, g: impl Fn(&str) -> Result<ExpressionAnimation>, lens: &Lens, room: (f32, f32), sigma: f32) -> Result<Bent> {
    let c = &gfx.compositor;
    let v2 = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let out = (sigma * 2.0).ceil();
    let (bw, bh) = (room.0 + out * 2.0, room.1 + out * 2.0);
    let corner = lens.corner();
    // Everything keeps this size, and the glass moves about in it: a blurred picture does not grow well.
    let flat = |s: &CompositionVisualSurface| -> Result<CompositionSurfaceBrush> {
        let b = c.CreateSurfaceBrushWithSurface(s)?;
        b.SetStretch(CompositionStretch::None)?;
        b.SetHorizontalAlignmentRatio(0.0)?;
        b.SetVerticalAlignmentRatio(0.0)?;
        Ok(b)
    };
    let of = |v: &Visual| -> Result<CompositionVisualSurface> {
        let s = c.CreateVisualSurface()?;
        s.SetSourceVisual(v)?;
        Ok(s)
    };
    let reach = (lens.reach() + out).ceil() + 1.0;
    // All that lies there is drawn once, into a picture as large as the box and what is reached for around it. Every picture on the
    // way is made only once as well: each costs the compositor more than what is in it.
    let wide = v2(bw + reach * 2.0, bh + reach * 2.0);
    let near = of(all)?;
    near.SetSourceSize(wide)?;
    near.StartAnimation(h!("SourceOffset"), &g(&format!("Vector2(g.px - {} * g.ax - {}, g.py - {} * g.ay - {})", room.0, out + reach, room.1, out + reach))?)?;
    // One pass of strips over the picture before it. That one is longer than the box by `reach` in the direction that is cut.
    let pass = |from: &CompositionVisualSurface, rows: bool| -> Result<Visual> {
        let (long, n, a, side) = if rows { (room.1, "h", "ay", bw + reach * 2.0) } else { (room.0, "w", "ax", bh) };
        let to = |along: f32, across: f32| if rows { v2(across, along) } else { v2(along, across) };
        let strips = lens.strips(rows, long, out);
        let made = c.CreateContainerVisual()?;
        made.SetSize(if rows { v2(side, bh) } else { v2(bw, side) })?;
        // What lies on top hides where the one below is too long.
        for part in [1, 0, 2] {
            let begins = ["0".to_string(), format!("{corner}"), format!("(g.{n} - {corner})")][part].clone();
            let at = format!("(({long} - g.{n}) * g.{a} + {out} + {begins})");
            let group = c.CreateContainerVisual()?;
            group.StartAnimation(h!("Offset"), &g(&if rows { format!("Vector3(0, {at}, 0)") } else { format!("Vector3({at}, 0, 0)") })?)?;
            for t in strips.iter().filter(|t| t.part == part) {
                let b = flat(from)?;
                let (along, across) = (format!("-({at} + {})", t.at + t.along + reach), -t.across);
                b.StartAnimation(h!("Offset"), &g(&if rows { format!("Vector2({across}, {along})") } else { format!("Vector2({along}, {across})") })?)?;
                let v = c.CreateSpriteVisual()?;
                // A little too large: between two that only touch, one would see through.
                v.SetSize(to(t.size + 1.0, side))?;
                let at = to(t.at, 0.0);
                v.SetOffset(Vector3 { X: at.X, Y: at.Y, Z: 0.0 })?;
                v.SetBrush(&b)?;
                group.Children()?.InsertAtTop(&v)?;
            }
            made.Children()?.InsertAtTop(&group)?;
        }
        made.cast()
    };
    let rows = pass(&near, true)?;
    let src = of(&rows)?;
    let mut keep = vec![rows];
    let src = if lens.low() {
        src.SetSourceOffset(v2(reach, 0.0))?;
        src
    } else {
        src.SetSourceSize(v2(wide.X, bh))?;
        let mesh = pass(&src, false)?;
        let src = of(&mesh)?;
        keep.push(mesh);
        src
    };
    src.SetSourceSize(v2(bw, bh))?;
    let mut soft = |sigma: f32| -> Result<CompositionSurfaceBrush> {
        let a = CompositionEffectSourceParameter::Create(h!("a"))?;
        let e = c.CreateEffectFactory(&Effect::blur(a.cast::<IGraphicsEffectSource>()?, sigma))?.CreateBrush()?;
        e.SetSourceParameter(h!("a"), &flat(&src)?)?;
        let v = c.CreateSpriteVisual()?;
        v.SetSize(v2(bw, bh))?;
        v.SetBrush(&e)?;
        let v: Visual = v.cast()?;
        let s = of(&v)?;
        s.SetSourceSize(v2(bw, bh))?;
        keep.push(v);
        let b = flat(&s)?;
        b.StartAnimation(h!("Offset"), &g(&format!("Vector2((g.w - {}) * g.ax - {out}, (g.h - {}) * g.ay - {out})", room.0, room.1))?)?;
        Ok(b)
    };
    let (inside, edge) = (soft(sigma)?, soft(sigma * EDGE)?);
    Ok(Bent { inside, edge, corner, _of: keep })
}

/// How much of the edge each point of a picture gets, for one that is stretched in its middle.
pub(crate) fn edge_pixels(lens: &Lens) -> Vec<u8> {
    let (w, h) = (lens.w as u32, lens.h as u32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            px.extend_from_slice(&[(lens.edge(lens.away(x as f32 + 0.5, y as f32 + 0.5).0) * 255.0).round() as u8; 4]);
        }
    }
    px
}
