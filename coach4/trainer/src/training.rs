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

// The tag travels with its row through the quota mixer and shuffle.
#[derive(Clone)]
pub struct Rows<R>(pub R, pub bool);
type Row = (ChessBoard, bool);
impl<R: DataReader<ChessBoard>> DataReader<Row> for Rows<R> {
    fn read_chunks<F: FnMut(&[Row]) -> bool>(&self, skip: usize, mut consume: F) {
        let mut tagged = Vec::new();
        self.0.read_chunks(skip, |rows| {
            for chunk in rows.chunks(4096) {
                tagged.clear();
                tagged.extend(chunk.iter().map(|&board| (board, self.1)));
                if consume(&tagged) {
                    return true;
                }
            }
            false
        });
    }
}

fn mapper(scale: f32, wdl: impl WdlScheduler) -> ModelInputsMapper<Row> {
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
        move |(pos, score_only): &Row, step, ((((stm, ntm), buckets), targets), weights)| {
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
            let blend = if *score_only {
                0.0
            } else {
                wdl.blend(step.batch(), step.superbatch(), step.final_superbatch())
            };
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

pub(crate) fn save_checkpoint<O: OptimiserState<ExecutionContext>>(
    trainer: &bullet_trainer::optimiser::Optimiser<ExecutionContext, O>,
    saved_format: &[bullet_trainer::model::SavedFormat],
    path: &str,
    shape: Shape,
    metadata: &crate::shape_metadata::TrainingMetadata,
) {
    save::save_to_checkpoint(trainer, saved_format, path);
    crate::shape_metadata::write_saved(Path::new(path), shape, metadata)
        .expect("write saved checkpoint shape metadata");
}

pub fn run<O: OptimiserState<ExecutionContext>>(
    trainer: &mut ValueTrainer<O, Chess768, NoOutputBuckets>,
    shape: Shape,
    schedule: &TrainingSchedule<impl LrScheduler, impl WdlScheduler>,
    settings: &LocalSettings,
    resume: bool,
    metadata: &crate::shape_metadata::TrainingMetadata,
    dataloader: &impl DataReader<Row>,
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
                let temp = format!("{path}.partial");
                std::fs::create_dir(&temp).expect("new checkpoint staging folder");
                save_checkpoint(trainer, &saved_format, &temp, shape, metadata);
                save::write_losses(&format!("{temp}/log.txt"), &error_record.borrow());
                let root = Path::new(&temp);
                for suffix in ["-mix.json", "-training.json"] {
                    let file = format!("{}{suffix}", schedule.net_id);
                    let original = Path::new(settings.output_directory).join(&file);
                    if original.is_file() {
                        std::fs::copy(original, root.join(file))
                            .expect("snapshot training parameters");
                    }
                }
                let mut hashes = std::collections::BTreeMap::new();
                for dir in [root.to_owned(), root.join("optimiser_state")] {
                    for entry in std::fs::read_dir(dir).unwrap() {
                        let file = entry.unwrap().path();
                        if file.is_file() {
                            hashes.insert(
                                file.strip_prefix(root).unwrap().to_owned(),
                                crate::text_data::sha256(&file),
                            );
                            std::fs::OpenOptions::new()
                                .write(true)
                                .open(file)
                                .unwrap()
                                .sync_all()
                                .unwrap();
                        }
                    }
                }
                let seal = root.join("complete.json");
                std::fs::write(&seal, serde_json::to_vec(&hashes).unwrap()).unwrap();
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(seal)
                    .unwrap()
                    .sync_all()
                    .unwrap();
                assert!(!Path::new(&path).exists(), "checkpoint already exists");
                std::fs::rename(temp, path).expect("commit complete checkpoint");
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
    #[test]
    fn mapper_keeps_pinned_scalar_targets_features_and_unit_weights() {
        let shape = Shape {
            hidden: 16,
            qb: 128,
            l1_clip: 0.99,
        };
        let pool = crate::progress_test_pool(shape);
        let step = run::Step::new(3, 10, 8, 6104);
        let positions: Vec<Row> = [
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1 | -800 | 0.0",
            "4k3/8/8/8/8/8/8/4K3 b - - 0 1 | 0 | 0.5",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 | 800 | 1.0",
        ]
        .iter()
        .flat_map(|s| [(s.parse().unwrap(), false), (s.parse().unwrap(), true)])
        .collect();
        let mapped = mapper(
            400.0,
            bullet::trainer::schedule::wdl::ConstantWDL { value: 0.3 },
        )
        .map(&pool, &positions, step, 2)
        .unwrap();
        let targets = mapped.inputs["targets"].as_slice::<f32>().unwrap();
        let weights = mapped.inputs["entry_weights"].as_slice::<f32>().unwrap();
        let stm = mapped.inputs["stm"].as_slice::<i32>().unwrap();
        let ntm = mapped.inputs["nstm"].as_slice::<i32>().unwrap();
        let buckets = mapped.inputs["buckets"].as_slice::<i32>().unwrap();
        for (i, (pos, score_only)) in positions.iter().enumerate() {
            let score = (1.0 / 400.0) * f32::from(pos.score());
            let sigmoid = 1.0 / (1.0 + (-score).exp());
            let result = f32::from(pos.result() as u8) / 2.0;
            let expected = if *score_only {
                sigmoid
            } else {
                0.3 * result + (1.0 - 0.3) * sigmoid
            };
            assert_eq!(targets[i].to_bits(), expected.to_bits());
            assert_eq!(weights[i], 1.0);
            assert_eq!(buckets[i], 0);
            let mut features = Vec::new();
            Chess768.map_features(pos, |a, b| features.push((a as i32, b as i32)));
            for (j, &(a, b)) in features.iter().enumerate() {
                assert_eq!(stm[i * 32 + j], a);
                assert_eq!(ntm[i * 32 + j], b);
            }
            if features.len() < 32 {
                assert_eq!(stm[i * 32 + features.len()], -1);
                assert_eq!(ntm[i * 32 + features.len()], -1);
            }
        }
    }
}
