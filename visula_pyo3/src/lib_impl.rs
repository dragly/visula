mod application;
mod event_loop;

use application::PyApplication;
use event_loop::PyEventLoop;

use bytemuck::{Pod, Zeroable};
use numpy::ndarray::Axis;
use numpy::PyReadonlyArray2;

use std::cell::RefCell;

use std::rc::Rc;

use pyo3::exceptions::PyRuntimeError;
use pyo3::types::PyFunction;
use pyo3::{buffer::PyBuffer, prelude::*};

use visula::post_process::config::{SkyMode, Tonemapping};
use visula::{
    Expression, InstanceBuffer, LineGeometry, LineMaterial, Lines, Renderable, SphereGeometry,
    SphereMaterial, Spheres,
};
use visula_core::glam::{Vec3, Vec4};
use visula_core::uuid::Uuid;
use visula_core::{UniformBufferInner, UniformField};
use visula_derive::Instance;
use wgpu::util::DeviceExt;
use wgpu::BufferUsages;

#[repr(C)]
#[derive(Clone, Copy, Instance, Pod, Zeroable)]
struct SphereData {
    position: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Instance, Pod, Zeroable)]
struct PointData {
    position: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Instance, Pod, Zeroable)]
struct FloatData {
    position: f32,
}

#[pyclass(name = "Spheres", unsendable, from_py_object)]
#[derive(Clone)]
struct PySpheres {
    pub position: Py<PyAny>,
    pub radius: Option<Py<PyAny>>,
    pub color: Option<Py<PyAny>>,
}

#[pymethods]
impl PySpheres {
    #[new]
    #[pyo3(signature = (position, radius=None, color=None))]
    fn new(position: Py<PyAny>, radius: Option<Py<PyAny>>, color: Option<Py<PyAny>>) -> Self {
        Self {
            position,
            radius,
            color,
        }
    }
}

#[pyclass(name = "Lines", unsendable, from_py_object)]
#[derive(Clone)]
struct PyLines {
    pub start: Py<PyAny>,
    pub end: Py<PyAny>,
    pub width: Option<Py<PyAny>>,
    pub color: Option<Py<PyAny>>,
}

#[pymethods]
impl PyLines {
    #[new]
    #[pyo3(signature = (start, end, width=None, color=None))]
    fn new(
        start: Py<PyAny>,
        end: Py<PyAny>,
        width: Option<Py<PyAny>>,
        color: Option<Py<PyAny>>,
    ) -> Self {
        Self {
            start,
            end,
            width,
            color,
        }
    }
}

#[pyclass(name = "Expression", unsendable, from_py_object)]
#[derive(Clone)]
struct PyExpression {
    inner: Expression,
}

#[pymethods]
impl PyExpression {
    fn add(&self, other: &PyExpression) -> PyExpression {
        PyExpression {
            inner: self.inner.clone() + other.inner.clone(),
        }
    }

    fn sub(&self, other: &PyExpression) -> PyExpression {
        PyExpression {
            inner: self.inner.clone() - other.inner.clone(),
        }
    }

    fn mul(&self, other: &PyExpression) -> PyExpression {
        PyExpression {
            inner: self.inner.clone() * other.inner.clone(),
        }
    }

    fn truediv(&self, other: &PyExpression) -> PyExpression {
        PyExpression {
            inner: self.inner.clone() / other.inner.clone(),
        }
    }

    fn floordiv(&self, other: &PyExpression) -> PyExpression {
        PyExpression {
            inner: (self.inner.clone() / other.inner.clone()).floor(),
        }
    }

    fn modulo(&self, other: &PyExpression) -> PyExpression {
        PyExpression {
            inner: self.inner.clone() % other.inner.clone(),
        }
    }

    fn pow(&self, other: &PyExpression) -> PyExpression {
        PyExpression {
            inner: self.inner.clone().pow(other.inner.clone()),
        }
    }

    fn neg(&self) -> PyExpression {
        Self {
            inner: -self.inner.clone(),
        }
    }

    fn cos(&self) -> PyExpression {
        Self {
            inner: self.inner.cos(),
        }
    }
    fn sin(&self) -> PyExpression {
        Self {
            inner: self.inner.sin(),
        }
    }
    fn tan(&self) -> PyExpression {
        Self {
            inner: self.inner.tan(),
        }
    }
    fn sqrt(&self) -> PyExpression {
        Self {
            inner: self.inner.sqrt(),
        }
    }
    fn abs(&self) -> PyExpression {
        Self {
            inner: self.inner.abs(),
        }
    }
    fn exp(&self) -> PyExpression {
        Self {
            inner: self.inner.exp(),
        }
    }
    fn log(&self) -> PyExpression {
        Self {
            inner: self.inner.log(),
        }
    }
    fn floor(&self) -> PyExpression {
        Self {
            inner: self.inner.floor(),
        }
    }
    fn ceil(&self) -> PyExpression {
        Self {
            inner: self.inner.ceil(),
        }
    }
    fn round(&self) -> PyExpression {
        Self {
            inner: self.inner.round(),
        }
    }
    fn fract(&self) -> PyExpression {
        Self {
            inner: self.inner.fract(),
        }
    }
    fn sign(&self) -> PyExpression {
        Self {
            inner: self.inner.sign(),
        }
    }
    fn length(&self) -> PyExpression {
        Self {
            inner: self.inner.length(),
        }
    }
    fn normalize(&self) -> PyExpression {
        Self {
            inner: self.inner.normalize(),
        }
    }
    fn min(&self, other: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.min(&other.inner),
        }
    }
    fn max(&self, other: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.max(&other.inner),
        }
    }
    fn dot(&self, other: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.dot(&other.inner),
        }
    }
    fn cross(&self, other: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.cross(&other.inner),
        }
    }
    fn distance(&self, other: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.distance(&other.inner),
        }
    }
    fn atan2(&self, other: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.atan2(&other.inner),
        }
    }
    fn step(&self, edge: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.step(&edge.inner),
        }
    }
    fn clamp(&self, low: &PyExpression, high: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.clamp(&low.inner, &high.inner),
        }
    }
    fn mix(&self, other: &PyExpression, amount: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.mix(&other.inner, &amount.inner),
        }
    }
    fn smoothstep(&self, edge_low: &PyExpression, edge_high: &PyExpression) -> PyExpression {
        Self {
            inner: self.inner.smoothstep(&edge_low.inner, &edge_high.inner),
        }
    }
}

pub struct SliderBank {
    inner: Rc<RefCell<UniformBufferInner>>,
    descriptor: Rc<RefCell<visula_core::UniformDescriptor>>,
    values: Vec<f32>,
}

impl SliderBank {
    fn new(device: &wgpu::Device) -> Self {
        // Placeholder that the first add() replaces; bind groups reject
        // zero-sized buffers.
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            mapped_at_creation: false,
            size: 16,
            label: Some("sliders"),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });

        SliderBank {
            inner: Rc::new(RefCell::new(UniformBufferInner {
                label: "sliders".to_owned(),
                buffer,
                handle: Uuid::new_v4(),
                bind_group,
                bind_group_layout: Rc::new(bind_group_layout),
            })),
            descriptor: Rc::new(RefCell::new(visula_core::UniformDescriptor {
                struct_name: "Sliders".to_owned(),
                variable_name: "sliders".to_owned(),
                struct_span: 0,
                fields: Vec::new(),
            })),
            values: Vec::new(),
        }
    }

    fn field_name(&self, name: &str, index: usize) -> String {
        let mut sanitized: String = name
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || character == '_' {
                    character
                } else {
                    '_'
                }
            })
            .collect();
        if sanitized
            .chars()
            .next()
            .is_none_or(|first| first.is_ascii_digit())
        {
            sanitized = format!("slider_{sanitized}");
        }
        let descriptor = self.descriptor.borrow();
        let taken = |candidate: &str| {
            descriptor
                .fields
                .iter()
                .any(|field| field.name == candidate)
        };
        let mut candidate = sanitized.clone();
        if taken(&candidate) {
            candidate = format!("{sanitized}_{index}");
        }
        while taken(&candidate) {
            candidate.push('_');
        }
        candidate
    }

    fn add(&mut self, device: &wgpu::Device, name: &str, value: f32) -> usize {
        let index = self.values.len();
        let field_name = self.field_name(name, index);
        self.values.push(value);

        // Uniform buffer bindings are typically required to be 16-byte aligned.
        let span = (self.values.len() * 4).div_ceil(16) * 16;

        {
            let mut descriptor = self.descriptor.borrow_mut();
            descriptor.fields.push(visula_core::UniformFieldDescriptor {
                name: field_name,
                size: 4,
                naga_type: naga::Type {
                    name: None,
                    inner: naga::TypeInner::Scalar(naga::Scalar {
                        kind: naga::ScalarKind::Float,
                        width: 4,
                    }),
                },
            });
            descriptor.struct_span = span as u32;
        }

        let mut padded = self.values.clone();
        padded.resize(span / 4, 0.0);

        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sliders"),
            contents: bytemuck::cast_slice(&padded),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });
        let mut inner = self.inner.borrow_mut();
        inner.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &inner.bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        inner.buffer = buffer;
        index
    }
}

#[pyclass(unsendable)]
pub struct PySlider {
    #[pyo3(get, set)]
    pub name: String,
    pub value: f32,
    #[pyo3(get, set)]
    pub minimum: f32,
    #[pyo3(get, set)]
    pub maximum: f32,
    #[pyo3(get, set)]
    pub step: f32,
    index: usize,
    inner: Rc<RefCell<UniformBufferInner>>,
    descriptor: Rc<RefCell<visula_core::UniformDescriptor>>,
    queue: wgpu::Queue,
}

impl PySlider {
    pub fn write_value(&self) {
        let inner = self.inner.borrow();
        self.queue.write_buffer(
            &inner.buffer,
            (self.index * 4) as u64,
            bytemuck::bytes_of(&self.value),
        );
    }
}

#[pymethods]
impl PySlider {
    #[new]
    #[pyo3(signature = (pyapplication, name, value=0.0, minimum=0.0, maximum=1.0, step=0.0))]
    fn new(
        pyapplication: &Bound<PyApplication>,
        name: &str,
        value: f32,
        minimum: f32,
        maximum: f32,
        step: f32,
    ) -> PyResult<Self> {
        let mut app_mut = pyapplication.borrow_mut();
        let app_mut = &mut *app_mut;
        let Some(ref application) = app_mut.application else {
            return Err(PyRuntimeError::new_err("Application not yet initialized"));
        };
        let bank = app_mut
            .slider_bank
            .get_or_insert_with(|| SliderBank::new(&application.device));
        let index = bank.add(&application.device, name, value);

        Ok(Self {
            name: name.to_owned(),
            value,
            minimum,
            maximum,
            step,
            index,
            inner: bank.inner.clone(),
            descriptor: bank.descriptor.clone(),
            queue: application.queue.clone(),
        })
    }

    #[getter]
    fn get_value(&self) -> f32 {
        self.value
    }

    #[setter]
    fn set_value(&mut self, value: f32) {
        self.value = value;
        self.write_value();
    }

    fn expression(&self) -> PyExpression {
        let inner = self.inner.borrow();
        PyExpression {
            inner: Expression::UniformField(UniformField {
                field_index: self.index,
                bind_group_layout: inner.bind_group_layout.clone(),
                buffer_handle: inner.handle,
                inner: self.inner.clone(),
                descriptor: self.descriptor.clone(),
            }),
        }
    }
}

#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
struct PyUniformField {
    name: String,
    ty: String,
    size: usize,
}

#[pymethods]
impl PyUniformField {
    #[new]
    fn new(name: &str, ty: &str, size: usize) -> Self {
        PyUniformField {
            name: name.to_owned(),
            ty: ty.to_owned(),
            size,
        }
    }
}

#[pyclass(unsendable)]
struct PyUniformBuffer {
    inner: Rc<RefCell<UniformBufferInner>>,
    fields: Vec<PyUniformField>,
    name: String,
    size: usize,
    queue: wgpu::Queue,
}

#[pymethods]
impl PyUniformBuffer {
    #[new]
    fn new(
        _py: Python,
        pyapplication: &PyApplication,
        fields: Vec<PyUniformField>,
        name: &str,
    ) -> PyResult<Self> {
        let PyApplication { application, .. } = pyapplication;
        let Some(application) = application else {
            return Err(PyRuntimeError::new_err("Application not yet initialized"));
        };

        let size = fields.iter().fold(0, |acc, field| acc + field.size);

        let usage = BufferUsages::UNIFORM | BufferUsages::COPY_DST;
        let buffer = application.device.create_buffer(&wgpu::BufferDescriptor {
            mapped_at_creation: false,
            size: size as u64,
            label: Some(name),
            usage,
        });

        let bind_group_layout =
            application
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: None,
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    }],
                });

        let bind_group = application
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });

        Ok(Self {
            inner: Rc::new(RefCell::new(UniformBufferInner {
                label: name.into(),
                buffer,
                handle: Uuid::new_v4(),
                bind_group,
                bind_group_layout: Rc::new(bind_group_layout),
            })),
            fields,
            name: name.into(),
            size,
            queue: application.queue.clone(),
        })
    }

    fn update(&self, py: Python, buffer: PyBuffer<u8>) -> PyResult<()> {
        let data = buffer.to_vec(py)?;
        let inner = self.inner.borrow_mut();
        self.queue.write_buffer(&inner.buffer, 0, &data);
        Ok(())
    }

    fn field(&self, field_index: usize) -> PyResult<PyExpression> {
        let mut descriptor_fields = Vec::new();
        for field in &self.fields {
            let naga_type_inner = match field.ty.as_ref() {
                "float" => match field.size {
                    4 => naga::TypeInner::Scalar(naga::Scalar {
                        kind: naga::ScalarKind::Float,
                        width: 4,
                    }),
                    t => {
                        return Err(PyRuntimeError::new_err(format!(
                            "Float with size {t:?} is not yet implemented"
                        )))
                    }
                },
                t => {
                    return Err(PyRuntimeError::new_err(format!(
                        "Field type {t:?} is not yet implemented"
                    )))
                }
            };

            descriptor_fields.push(visula_core::UniformFieldDescriptor {
                name: field.name.clone(),
                size: field.size as u32,
                naga_type: naga::Type {
                    name: None,
                    inner: naga_type_inner,
                },
            });
        }

        let descriptor = Rc::new(RefCell::new(visula_core::UniformDescriptor {
            struct_name: self.name.clone(),
            variable_name: self.name.to_lowercase(),
            struct_span: self.size as u32,
            fields: descriptor_fields,
        }));

        Ok(PyExpression {
            inner: Expression::UniformField(UniformField {
                field_index,
                bind_group_layout: self.inner.borrow().bind_group_layout.clone(),
                buffer_handle: self.inner.borrow().handle,
                inner: self.inner.clone(),
                descriptor,
            }),
        })
    }
}

impl PyUniformBuffer {
    // TODO: Create instance on Rust side that
    // includes the relevant code to generate the shader
}

#[pyclass(unsendable)]
struct PyInstanceBuffer {
    inner: InstanceBuffer<FloatData>,
}

#[pymethods]
impl PyInstanceBuffer {
    #[new]
    fn new(py: Python, pyapplication: &PyApplication, obj: Py<PyAny>) -> PyResult<Self> {
        let PyApplication { application, .. } = pyapplication;
        let Some(application) = application else {
            return Err(PyRuntimeError::new_err("Application not yet initialized"));
        };
        let x = obj.extract::<PyBuffer<f64>>(py)?;
        let buffer = InstanceBuffer::<FloatData>::new(&application.device);
        let point_data: Vec<FloatData> = x
            .to_vec(py)?
            .iter()
            .copied()
            .map(|x| FloatData { position: x as f32 })
            .collect();
        buffer.update(&application.device, &application.queue, &point_data);
        Ok(PyInstanceBuffer { inner: buffer })
    }

    fn update_buffer(
        &self,
        py: Python,
        pyapplication: &PyApplication,
        data: Py<PyAny>,
    ) -> PyResult<()> {
        let PyApplication { application, .. } = pyapplication;
        let Some(application) = application else {
            return Err(PyRuntimeError::new_err("Application not yet initialized"));
        };
        let x = data.extract::<PyBuffer<f64>>(py)?;
        let point_data: Vec<FloatData> = x
            .to_vec(py)?
            .iter()
            .copied()
            .map(|x| FloatData { position: x as f32 })
            .collect();
        self.inner
            .update(&application.device, &application.queue, &point_data);
        Ok(())
    }

    fn instance(&self) -> PyExpression {
        PyExpression {
            inner: self.inner.instance().position,
        }
    }
}

#[pyfunction]
#[pyo3(signature = (value, name="viridis"))]
fn colormap(value: &PyExpression, name: &str) -> PyResult<PyExpression> {
    let map = match name.to_lowercase().as_str() {
        "viridis" => visula_core::Colormap::Viridis,
        "plasma" => visula_core::Colormap::Plasma,
        "magma" => visula_core::Colormap::Magma,
        "inferno" => visula_core::Colormap::Inferno,
        _ => {
            return Err(PyRuntimeError::new_err(format!(
                "Unknown colormap '{name}', expected one of: viridis, plasma, magma, inferno"
            )))
        }
    };
    Ok(PyExpression {
        inner: visula_core::colormap(&value.inner, map),
    })
}

#[pyfunction]
fn srgb(hex: u32) -> (f32, f32, f32) {
    visula_core::srgb(hex).into()
}

#[pyfunction]
fn srgb_u8(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    visula_core::srgb_u8(r, g, b).into()
}

#[pyfunction]
fn srgb_to_linear(value: &PyExpression) -> PyExpression {
    PyExpression {
        inner: visula_core::srgb_to_linear(&value.inner),
    }
}

#[pyfunction]
fn vec2(x: &PyExpression, y: &PyExpression) -> PyExpression {
    PyExpression {
        inner: visula_core::vec2(&x.inner, &y.inner),
    }
}

#[pyfunction]
fn vec3(x: &PyExpression, y: &PyExpression, z: &PyExpression) -> PyExpression {
    PyExpression {
        inner: visula_core::vec3(&x.inner, &y.inner, &z.inner),
    }
}

#[pyfunction]
fn vec4(x: &PyExpression, y: &PyExpression, z: &PyExpression, w: &PyExpression) -> PyExpression {
    PyExpression {
        inner: visula_core::vec4(&x.inner, &y.inner, &z.inner, &w.inner),
    }
}

#[pyfunction]
fn mat4(
    x_axis: &PyExpression,
    y_axis: &PyExpression,
    z_axis: &PyExpression,
    w_axis: &PyExpression,
) -> PyExpression {
    PyExpression {
        inner: visula_core::mat4(&x_axis.inner, &y_axis.inner, &z_axis.inner, &w_axis.inner),
    }
}

#[pyfunction]
fn convert(py: Python, pyapplication: &PyApplication, obj: Py<PyAny>) -> PyResult<PyExpression> {
    let PyApplication { application, .. } = pyapplication;
    let Some(application) = application else {
        return Err(PyRuntimeError::new_err("Application not yet initialized"));
    };
    if let Ok(expr) = obj.extract::<PyExpression>(py) {
        return Ok(expr);
    }
    if let Ok(inner) = obj.getattr(py, "inner") {
        if let Ok(expr) = inner.extract::<PyExpression>(py) {
            return Ok(expr);
        }
    }
    if let Ok(x) = obj.extract::<PyReadonlyArray2<f64>>(py) {
        let array = x.as_array();
        let major_axis = {
            if let Some(index) = array.shape().iter().position(|&size| size == 3) {
                match index {
                    0 => 1,
                    1 => 0,
                    i => {
                        return Err(PyRuntimeError::new_err(format!(
                            "Got index {i} in what was supposed to be a 2D array"
                        )))
                    }
                }
            } else {
                return Err(PyRuntimeError::new_err(
                    "Must have a dimension with three elements",
                ));
            }
        };
        let buffer = InstanceBuffer::<PointData>::new(&application.device);
        let instance = buffer.instance();
        let point_data: Vec<PointData> = x
            .as_array()
            .axis_iter(Axis(major_axis))
            .map(|v| PointData {
                position: [v[0] as f32, v[1] as f32, v[2] as f32],
            })
            .collect();

        buffer.update(&application.device, &application.queue, &point_data);

        return Ok(PyExpression {
            inner: instance.position,
        });
    }
    if let Ok(x) = obj.extract::<PyBuffer<f64>>(py) {
        let buffer = InstanceBuffer::<FloatData>::new(&application.device);
        let instance = buffer.instance();
        let point_data: Vec<FloatData> = x
            .to_vec(py)?
            .iter()
            .copied()
            .map(|x| FloatData { position: x as f32 })
            .collect();

        buffer.update(&application.device, &application.queue, &point_data);

        return Ok(PyExpression {
            inner: instance.position,
        });
    }
    if let Ok(x) = obj.extract::<PyBuffer<f32>>(py) {
        let buffer = InstanceBuffer::<FloatData>::new(&application.device);
        let instance = buffer.instance();
        let point_data: Vec<FloatData> = x
            .to_vec(py)?
            .iter()
            .copied()
            .map(|x| FloatData { position: x })
            .collect();

        buffer.update(&application.device, &application.queue, &point_data);

        return Ok(PyExpression {
            inner: instance.position,
        });
    }
    if let Ok(x) = obj.extract::<f32>(py) {
        return Ok(PyExpression { inner: x.into() });
    }
    if let Ok(x) = obj.extract::<Vec<f32>>(py) {
        if x.len() == 3 {
            return Ok(PyExpression {
                inner: Vec3::new(x[0], x[1], x[2]).into(),
            });
        }
        if x.len() == 4 {
            return Ok(PyExpression {
                inner: Vec4::new(x[0], x[1], x[2], x[3]).into(),
            });
        }
        return Err(PyRuntimeError::new_err(format!(
            "Vec of length {} is not supported",
            x.len()
        )));
    }
    Err(PyRuntimeError::new_err(format!(
        "No support for obj: {obj}"
    )))
}

fn convert_or(
    py: Python,
    pyapplication: &PyApplication,
    obj: &Option<Py<PyAny>>,
    default: Expression,
) -> PyResult<Expression> {
    match obj {
        Some(obj) => Ok(convert(py, pyapplication, obj.clone_ref(py))?.inner),
        None => Ok(default),
    }
}

fn tonemapping(name: &str) -> PyResult<Tonemapping> {
    match name {
        "aces" => Ok(Tonemapping::AcesFilmic),
        "reinhard" => Ok(Tonemapping::Reinhard),
        "none" => Ok(Tonemapping::None),
        _ => Err(PyRuntimeError::new_err(format!(
            "Unknown tonemapping '{name}', expected one of: aces, reinhard, none"
        ))),
    }
}

#[pyfunction]
#[pyo3(signature = (py_application, py_renderables, clear_color, tonemapping, update=None, controls=Vec::new()))]
fn show(
    py: Python,
    py_application: &Bound<PyApplication>,
    py_renderables: Vec<Py<PyAny>>,
    clear_color: Option<[f64; 3]>,
    tonemapping: &str,
    update: Option<Py<PyFunction>>,
    controls: Vec<Py<PySlider>>,
) -> PyResult<()> {
    {
        let tonemapping = self::tonemapping(tonemapping)?;
        let mut py_application_mut = py_application.borrow_mut();
        let Some(ref application) = py_application_mut.application else {
            return Err(PyRuntimeError::new_err("Application not yet initialized"));
        };
        application.window.request_redraw();
        let renderables: Vec<Box<dyn Renderable>> = py_renderables
            .iter()
            .map(|renderable| -> PyResult<Box<dyn Renderable>> {
                if let Ok(pysphere) = renderable.extract::<PySpheres>(py) {
                    return Ok(Box::new(
                        Spheres::new(
                            &application.rendering_descriptor(),
                            &SphereGeometry {
                                position: convert(py, &py_application_mut, pysphere.position)?
                                    .inner,
                                radius: convert_or(
                                    py,
                                    &py_application_mut,
                                    &pysphere.radius,
                                    1.0.into(),
                                )?,
                                color: convert_or(
                                    py,
                                    &py_application_mut,
                                    &pysphere.color,
                                    Vec3::ONE.into(),
                                )?,
                            },
                            &SphereMaterial::default(),
                        )
                        .map_err(|e| {
                            PyRuntimeError::new_err(format!("Failed to create spheres: {e}"))
                        })?,
                    ));
                }
                if let Ok(pylines) = renderable.extract::<PyLines>(py) {
                    return Ok(Box::new(
                        Lines::new(
                            &application.rendering_descriptor(),
                            &LineGeometry {
                                start: convert(py, &py_application_mut, pylines.start)?.inner,
                                end: convert(py, &py_application_mut, pylines.end)?.inner,
                                width: convert_or(
                                    py,
                                    &py_application_mut,
                                    &pylines.width,
                                    1.0.into(),
                                )?,
                                color: convert_or(
                                    py,
                                    &py_application_mut,
                                    &pylines.color,
                                    Vec3::ONE.into(),
                                )?,
                            },
                            &LineMaterial::default(),
                        )
                        .map_err(|e| {
                            PyRuntimeError::new_err(format!("Failed to create lines: {e}"))
                        })?,
                    ));
                }
                Err(PyRuntimeError::new_err(format!(
                    "Unsupported renderable type: {renderable}"
                )))
            })
            .collect::<PyResult<Vec<_>>>()?;

        py_application_mut.renderables = renderables;
        py_application_mut.update = update;
        py_application_mut.controls = controls;
        if let Some([r, g, b]) = clear_color {
            py_application_mut.clear_color = wgpu::Color { r, g, b, a: 1.0 };
        }
        if let Some(application) = py_application_mut.application.as_mut() {
            application.view.post_processor.config.tonemapping = tonemapping;
            if clear_color.is_some() {
                application.view.post_processor.config.sky.mode = SkyMode::Off;
            }
        }
    }

    Ok(())
}

#[pymodule]
#[pyo3(name = "_visula_pyo3")]
fn visula_pyo3(_py: Python, m: &Bound<PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(show, m)?)?;
    m.add_function(wrap_pyfunction!(convert, m)?)?;
    m.add_function(wrap_pyfunction!(colormap, m)?)?;
    m.add_function(wrap_pyfunction!(srgb, m)?)?;
    m.add_function(wrap_pyfunction!(srgb_u8, m)?)?;
    m.add_function(wrap_pyfunction!(srgb_to_linear, m)?)?;
    m.add_function(wrap_pyfunction!(vec2, m)?)?;
    m.add_function(wrap_pyfunction!(vec3, m)?)?;
    m.add_function(wrap_pyfunction!(vec4, m)?)?;
    m.add_function(wrap_pyfunction!(mat4, m)?)?;
    m.add_class::<PySpheres>()?;
    m.add_class::<PyLines>()?;
    m.add_class::<PyExpression>()?;
    m.add_class::<PyApplication>()?;
    m.add_class::<PyEventLoop>()?;
    m.add_class::<PyInstanceBuffer>()?;
    m.add_class::<PyUniformBuffer>()?;
    m.add_class::<PyUniformField>()?;
    m.add_class::<PySlider>()?;
    Ok(())
}
