//! Loads an ONNX file that is part of the program and runs it with tract.

use crate::error::{NanopottError, Result};
use std::sync::Arc;
use tract_onnx::prelude::*;

pub struct Network {
    plan: Arc<TypedRunnableModel>,
    shape: [usize; 4],
}

impl Network {
    /// `shape` is batch, channels, height, width. It replaces the one in the file.
    pub fn load(onnx: &[u8], shape: [usize; 4]) -> Result<Self> {
        prepare(onnx, shape)
            .map(|plan| Self { plan, shape })
            .map_err(failed)
    }

    pub fn run(&self, pixels: &[f32]) -> Result<Vec<Vec<f32>>> {
        self.outputs(pixels).map_err(failed)
    }

    fn outputs(&self, pixels: &[f32]) -> TractResult<Vec<Vec<f32>>> {
        let input = Tensor::from_shape(&self.shape, pixels)?;
        let outputs = self.plan.run(tvec!(input.into()))?;
        outputs
            .iter()
            .map(|output| Ok(output.try_as_plain_ram()?.as_slice::<f32>()?.to_vec()))
            .collect()
    }
}

fn prepare(onnx: &[u8], shape: [usize; 4]) -> TractResult<Arc<TypedRunnableModel>> {
    tract_onnx::onnx()
        // They only fit the size in the file
        .with_ignore_value_info(true)
        .with_ignore_output_shapes(true)
        .model_for_read(&mut &onnx[..])?
        .with_input_fact(0, f32::fact(shape).into())?
        .into_optimized()?
        .into_runnable()
}

fn failed(err: TractError) -> NanopottError {
    NanopottError::Model(format!("{err:#}"))
}
