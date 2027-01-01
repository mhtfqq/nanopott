//! Loads an ONNX file that is part of the program and runs it with tract.

use anyhow::Result;
use std::sync::Arc;
use tract_onnx::prelude::*;

pub struct Network {
    plan: Arc<TypedRunnableModel>,
    shape: [usize; 4],
}

impl Network {
    /// `shape` is batch, channels, height, width. It replaces the one in the file.
    pub fn load(onnx: &[u8], shape: [usize; 4]) -> Result<Self> {
        let plan = tract_onnx::onnx()
            .with_ignore_value_info(true)
            .with_ignore_output_shapes(true)
            .model_for_read(&mut &onnx[..])?
            .with_input_fact(0, f32::fact(shape).into())?
            .into_optimized()?
            .into_runnable()?;
        Ok(Self { plan, shape })
    }

    pub fn run(&self, pixels: &[f32]) -> Result<Vec<Vec<f32>>> {
        let input = Tensor::from_shape(&self.shape, pixels)?;
        let outputs = self.plan.run(tvec!(input.into()))?;
        outputs
            .iter()
            .map(|output| Ok(output.try_as_plain_ram()?.as_slice::<f32>()?.to_vec()))
            .collect()
    }
}
