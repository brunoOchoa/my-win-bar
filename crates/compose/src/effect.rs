//! Minimal effect graph nodes for `CompositionEffectFactory`: the compositor only needs to be
//! told which Direct2D effect it is and what its properties are.
use windows::core::*;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;

pub enum Value {
    F32(f32),
    U32(u32),
    Bool(bool),
    Many(Vec<f32>),
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
pub struct Effect {
    id: GUID,
    values: Vec<Value>,
    sources: Vec<IGraphicsEffectSource>,
}

impl Effect {
    pub fn saturation(source: IGraphicsEffectSource, amount: f32) -> IGraphicsEffect {
        Effect { id: CLSID_D2D1Saturation, values: vec![Value::F32(amount)], sources: vec![source] }.into()
    }
    /// Every colour times `slope`, plus `lift`: bright things behind the glass stay behind it.
    pub fn level(source: IGraphicsEffectSource, slope: f32, lift: f32) -> IGraphicsEffect {
        let one = |lift, slope| [Value::F32(lift), Value::F32(slope), Value::Bool(false)];
        let values = [one(lift, slope), one(lift, slope), one(lift, slope), one(0.0, 1.0)].into_iter().flatten().chain([Value::Bool(true)]).collect();
        Effect { id: CLSID_D2D1LinearTransfer, values, sources: vec![source] }.into()
    }
    /// The brighter it is, the darker it gets: `slope` times what is black, and `less` of it gone where it is white. So dark things keep
    /// their colours, and words can be read on bright ones. `source` makes it twice: the compositor only takes trees.
    pub fn shaded(source: impl Fn() -> Result<IGraphicsEffectSource>, slope: f32, less: f32) -> Result<IGraphicsEffect> {
        let mut m = vec![];
        for w in [0.2126f32, 0.7152, 0.0722] {
            m.extend([-less * w, -less * w, -less * w, 0.0]);
        }
        m.extend([0.0, 0.0, 0.0, 1.0, slope, slope, slope, 0.0]);
        // The alpha is premultiplied; nothing leaves 0–1.
        let gain: IGraphicsEffect = Effect { id: CLSID_D2D1ColorMatrix, values: vec![Value::Many(m), Value::U32(1), Value::Bool(true)], sources: vec![source()?] }.into();
        Ok(Effect { id: CLSID_D2D1ArithmeticComposite, values: vec![Value::Many(vec![1.0, 0.0, 0.0, 0.0]), Value::Bool(true)], sources: vec![source()?, gain.cast()?] }.into())
    }
    /// `source` where `mask` is not transparent.
    pub fn within(source: IGraphicsEffectSource, mask: IGraphicsEffectSource) -> IGraphicsEffect {
        Effect { id: CLSID_D2D1AlphaMask, values: vec![], sources: vec![source, mask] }.into()
    }
    pub fn blur(source: IGraphicsEffectSource, sigma: f32) -> IGraphicsEffect {
        // Deviation, optimisation (balanced), border (hard: no transparent edge creeping in).
        Effect { id: CLSID_D2D1GaussianBlur, values: vec![Value::F32(sigma), Value::U32(1), Value::U32(1)], sources: vec![source] }.into()
    }
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        match self.values.get(i as usize) {
            Some(Value::F32(v)) => PropertyValue::CreateSingle(*v)?.cast(),
            Some(Value::Bool(v)) => PropertyValue::CreateBoolean(*v)?.cast(),
            Some(Value::Many(v)) => PropertyValue::CreateSingleArray(v)?.cast(),
            Some(Value::U32(v)) => PropertyValue::CreateUInt32(*v)?.cast(),
            None => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        self.sources.get(i as usize).cloned().ok_or_else(|| E_INVALIDARG.into())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}
