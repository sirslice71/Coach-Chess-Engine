//! Adapter for Bullet d8a6bee's ValueTrainer::run, using its public observer hook.
//! Mapper, loss log and save cadence match its scalar Chess768 defaults.
//! Adapted from Bullet (c) 2023 Jamie Whiting, MIT; see BULLET-ADAPTER-LICENSE.
use std::{cell::RefCell, path::Path};

use bullet::{
    game::inputs::{Chess768, SparseInputType},
    nn::ExecutionContext,
    trainer::{
        schedule::{TrainingSchedule, lr::LrScheduler, wdl::WdlScheduler},
        settings::LocalSettings,
    },
    value::{NoOutputBuckets, ValueTrainer, loader::LoadableDataType, save},
};
use bullet_trainer::{
    model::{ModelInputs, ModelInputsMapper},
    optimiser::OptimiserState,
    reader::{DataReader, ReadMapLoader},
    run::{self, TrainingEvent, logger},
};
use bulletformat::ChessBoard;

use crate::{Shape, progress::Progress, saved_format};

fn mapper(scale: f32, wdl: impl WdlScheduler) -> ModelInputsMapper<ChessBoard> {
    let inp = Chess768;
    let nnz = inp.max_active();
    let num = inp.num_inputs();
    let rscale = 1.0 / scale;
    let inputs = ModelInputs::default()
        .add_sparse("stm", (num, 1), nnz)
        .add_sparse("nstm", (num, 1), nnz)
        .add_sparse("buckets", (1, 1), 1)
        .add_dense("targets", (1, 1))
        .add_dense("entry_weights", (1, 1));
    ModelInputsMapper::build(
        &inputs,
        move |pos: &ChessBoard, step, ((((stm, ntm), buckets), targets), weights)| {
            let mut cnt = 0;
            inp.map_features(pos, |our, opp| {
                assert!(
                    our < num && opp < num,
                    "Input feature index exceeded input size!"
                );
                stm[cnt] = our as i32;
                ntm[cnt] = opp as i32;
                cnt += 1;
            });
            if cnt < nnz {
                stm[cnt] = -1;
                ntm[cnt] = -1;
            }
            assert!(
                cnt <= nnz,
                "More inputs provided than the specified maximum!"
            );
            buckets[0] = 0;
            weights[0] = 1.0;
            let score = 1.0 / (1.0 + (-rscale * f32::from(pos.score())).exp());
            let result = f32::from(pos.result() as u8) / 2.0;
            let blend = wdl.blend(step.batch(), step.superbatch(), step.final_superbatch());
            assert!(
                (0.0..=1.0).contains(&blend),
                "WDL proportion must be in [0, 1]"
            );
            targets[0] = blend * result + (1.0 - blend) * score;
        },
    )
}

fn record(progress: &mut Progress, event: &TrainingEvent) {
    if let TrainingEvent::SuperbatchCompleted {
        step,
        loss,
        superbatch_elapsed,
        ..
    } = event
    {
        progress
            .completed(step.superbatch(), *superbatch_elapsed, *loss)
            .expect("write completed-superbatch progress");
    }
}

pub fn run<O: OptimiserState<ExecutionContext>>(
    trainer: &mut ValueTrainer<O, Chess768, NoOutputBuckets>,
    shape: Shape,
    schedule: &TrainingSchedule<impl LrScheduler, impl WdlScheduler>,
    settings: &LocalSettings,
    resume: bool,
    dataloader: &impl DataReader<ChessBoard>,
) {
    let mut progress = Progress::start(
        Path::new(settings.output_directory),
        &schedule.net_id,
        schedule.steps.start_superbatch,
        schedule.steps.end_superbatch,
        resume,
    )
    .expect("write initial trainer progress");
    logger::clear_colours();
    println!("{}", logger::ansi("Training Preamble", "34;1"));
    schedule.display();
    settings.display();
    if settings.test_set.is_some() {
        println!(
            "{}",
            logger::ansi(
                "Warning: Validation data not currently implemented! Please bother me on discord.",
                "31"
            )
        );
    }
    let steps = schedule.steps;
    let dataloader = ReadMapLoader::new(
        dataloader.clone(),
        mapper(schedule.eval_scale, schedule.wdl_scheduler.clone()),
        settings.threads.clamp(1, u8::MAX.into()) as u8,
    );
    let _ = std::fs::create_dir(settings.output_directory);
    let lr_scheduler = schedule.lr_scheduler.clone();
    let saved_format = saved_format(shape);
    let error_record = RefCell::new(Vec::new());
    let mut loss_sum = 0.0;
    let mut ticks_since_last = 0.0;
    let mut console = logger::ConsoleObserver::new(steps, 128);
    run::train_with_observer(
        &mut trainer.optimiser,
        run::TrainingSchedule {
            steps,
            log_rate: 128,
            lr_schedule: lr_scheduler.boxed(),
            track_grad_norms: false,
        },
        dataloader,
        |_, step, error| {
            loss_sum += error;
            ticks_since_last += 1.0;
            if step.batch().is_multiple_of(32) || step.batch() + 1 == step.batches_per_superbatch()
            {
                let normalised_loss = loss_sum / ticks_since_last;
                error_record
                    .borrow_mut()
                    .push((step.superbatch(), step.batch(), normalised_loss));
                loss_sum = 0.0;
                ticks_since_last = 0.0;
            }
        },
        |trainer, step| {
            let superbatch = step.superbatch();
            if superbatch.is_multiple_of(schedule.save_rate)
                || superbatch == step.final_superbatch()
            {
                let name = format!("{}-{superbatch}", schedule.net_id);
                let path = format!("{}/{name}", settings.output_directory);
                std::fs::create_dir(path.as_str()).unwrap_or(());
                save::save_to_checkpoint(trainer, &saved_format, &path);
                save::write_losses(&format!("{path}/log.txt"), &error_record.borrow());
                println!("Saved [{}]", logger::ansi(name, 31));
            }
        },
        &mut |event| {
            console.on_event(event);
            record(&mut progress, event);
        },
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    #[test]
    fn only_completed_optimizer_superbatches_update_dashboard() {
        let dir = std::env::temp_dir().join(format!(
            "coach-progress-hook-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut p = Progress::start(&dir, "net", 1, 8, false).unwrap();
        let path = dir.join("net.progress.json");
        let initial = fs::read(&path).unwrap();
        let steps = run::TrainingSteps {
            batch_size: 16384,
            batches_per_superbatch: 6104,
            start_superbatch: 1,
            end_superbatch: 8,
        };
        let step = run::Step::from(steps);
        record(
            &mut p,
            &TrainingEvent::BatchCompleted {
                step,
                loss: 0.5,
                learning_rate: 0.001,
                elapsed: Duration::from_secs(5),
                superbatch_elapsed: Duration::from_secs(5),
                grad_norm: None,
            },
        );
        assert_eq!(fs::read(&path).unwrap(), initial);
        record(
            &mut p,
            &TrainingEvent::SuperbatchCompleted {
                step,
                loss: 0.125,
                elapsed: Duration::from_secs(20),
                superbatch_elapsed: Duration::from_secs(19),
            },
        );
        let row: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(row["superbatch"], 1);
        assert_eq!(row["seconds_last_superbatch"], 19.0);
        assert_eq!(row["loss"], 0.125);
        fs::remove_dir_all(dir).unwrap();
    }
}
