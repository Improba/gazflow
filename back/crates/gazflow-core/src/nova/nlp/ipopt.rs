//! Single-language adapter for the stable 32-bit-index Ipopt C interface.

use std::{
    ffi::{CStr, c_char, c_double, c_int, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::NonNull,
    slice,
    sync::Mutex,
};

type Index = c_int;
type Number = c_double;
// Ipopt 3.14 turned its C `Bool` from an int into a one-byte `bool`. The build
// script reads the installed header, since a mismatch corrupts callback results.
#[cfg(not(ipopt_byte_bool))]
type Flag = c_int;
#[cfg(ipopt_byte_bool)]
type Flag = u8;
type Problem = *mut c_void;
type User = *mut c_void;
type Objective = extern "C" fn(Index, *mut Number, Flag, *mut Number, User) -> Flag;
type Constraints = extern "C" fn(Index, *mut Number, Flag, Index, *mut Number, User) -> Flag;
type Jacobian = extern "C" fn(
    Index,
    *mut Number,
    Flag,
    Index,
    Index,
    *mut Index,
    *mut Index,
    *mut Number,
    User,
) -> Flag;
type Hessian = extern "C" fn(
    Index,
    *mut Number,
    Flag,
    Number,
    Index,
    *mut Number,
    Flag,
    Index,
    *mut Index,
    *mut Index,
    *mut Number,
    User,
) -> Flag;

// See IpStdCInterface.h from Ipopt 3.11.9. Ipopt copies the bounds during problem creation.
#[link(name = "ipopt")]
unsafe extern "C" {
    fn CreateIpoptProblem(
        n: Index,
        lower: *mut Number,
        upper: *mut Number,
        m: Index,
        constraint_lower: *mut Number,
        constraint_upper: *mut Number,
        jacobian_nonzeros: Index,
        hessian_nonzeros: Index,
        index_style: Index,
        objective: Option<Objective>,
        constraints: Option<Constraints>,
        gradient: Option<Objective>,
        jacobian: Option<Jacobian>,
        hessian: Option<Hessian>,
    ) -> Problem;
    fn FreeIpoptProblem(problem: Problem);
    fn AddIpoptStrOption(problem: Problem, key: *mut c_char, value: *mut c_char) -> Flag;
    fn AddIpoptNumOption(problem: Problem, key: *mut c_char, value: Number) -> Flag;
    fn AddIpoptIntOption(problem: Problem, key: *mut c_char, value: Index) -> Flag;
    fn IpoptSolve(
        problem: Problem,
        variables: *mut Number,
        constraints: *mut Number,
        objective: *mut Number,
        lambda: *mut Number,
        multiplier_lower: *mut Number,
        multiplier_upper: *mut Number,
        user: User,
    ) -> Index;
}

pub(crate) trait Evaluate {
    fn objective(&self, x: &[f64]) -> Result<f64, String>;
    fn gradient(&self, x: &[f64], values: &mut [f64]) -> Result<(), String>;
    fn constraints(&self, x: &[f64], values: &mut [f64]) -> Result<(), String>;
    fn jacobian(&self, x: &[f64], values: &mut [f64]) -> Result<(), String>;
    fn hessian(
        &self,
        x: &[f64],
        objective_factor: f64,
        lambda: &[f64],
        values: &mut [f64],
    ) -> Result<(), String>;
}

pub(crate) struct Definition {
    pub variable_bounds: Vec<[f64; 2]>,
    pub constraint_bounds: Vec<[f64; 2]>,
    pub jacobian: Vec<(usize, usize)>,
    pub hessian: Vec<(usize, usize)>,
}

pub(crate) struct Outcome {
    pub status: i32,
    pub objective: f64,
    pub last_callback_error: Option<String>,
}

struct Handle(NonNull<c_void>);

impl Drop for Handle {
    fn drop(&mut self) {
        // The handle came from CreateIpoptProblem and is freed exactly once.
        unsafe { FreeIpoptProblem(self.0.as_ptr()) };
    }
}

struct Context<'a> {
    evaluator: &'a dyn Evaluate,
    definition: &'a Definition,
    last_error: Option<String>,
}

impl Context<'_> {
    unsafe fn callback<F>(user: User, f: F) -> Flag
    where
        F: FnOnce(&Self) -> Result<(), String>,
    {
        if user.is_null() {
            return 0;
        }
        // IpoptSolve calls back synchronously before the stack-owned context is dropped.
        let context = unsafe { &mut *user.cast::<Self>() };
        match catch_unwind(AssertUnwindSafe(|| f(context))) {
            Ok(Ok(())) => 1,
            Ok(Err(message)) => {
                context.last_error = Some(message);
                0
            }
            Err(_) => {
                context.last_error = Some("panic while evaluating the NLP".to_owned());
                0
            }
        }
    }
}

unsafe fn input<'a>(p: *const Number, n: Index) -> &'a [f64] {
    if n == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(p, n as usize) }
    }
}

unsafe fn output<'a, T>(p: *mut T, n: Index) -> &'a mut [T] {
    if n == 0 {
        &mut []
    } else {
        unsafe { slice::from_raw_parts_mut(p, n as usize) }
    }
}

extern "C" fn objective(
    n: Index,
    x: *mut Number,
    _: Flag,
    result: *mut Number,
    user: User,
) -> Flag {
    unsafe {
        Context::callback(user, |c| {
            *result = c.evaluator.objective(input(x, n))?;
            Ok(())
        })
    }
}

extern "C" fn gradient(n: Index, x: *mut Number, _: Flag, result: *mut Number, user: User) -> Flag {
    unsafe {
        Context::callback(user, |c| {
            c.evaluator.gradient(input(x, n), output(result, n))
        })
    }
}

extern "C" fn constraints(
    n: Index,
    x: *mut Number,
    _: Flag,
    m: Index,
    result: *mut Number,
    user: User,
) -> Flag {
    unsafe {
        Context::callback(user, |c| {
            c.evaluator.constraints(input(x, n), output(result, m))
        })
    }
}

fn write_pattern(pattern: &[(usize, usize)], rows: &mut [Index], columns: &mut [Index]) {
    for ((row, column), &(i, j)) in rows.iter_mut().zip(columns).zip(pattern) {
        *row = i as Index;
        *column = j as Index;
    }
}

extern "C" fn jacobian(
    n: Index,
    x: *mut Number,
    _: Flag,
    _: Index,
    nnz: Index,
    rows: *mut Index,
    columns: *mut Index,
    values: *mut Number,
    user: User,
) -> Flag {
    unsafe {
        Context::callback(user, |c| {
            if values.is_null() {
                write_pattern(
                    &c.definition.jacobian,
                    output(rows, nnz),
                    output(columns, nnz),
                );
                Ok(())
            } else {
                c.evaluator.jacobian(input(x, n), output(values, nnz))
            }
        })
    }
}

extern "C" fn hessian(
    n: Index,
    x: *mut Number,
    _: Flag,
    objective_factor: Number,
    m: Index,
    lambda: *mut Number,
    _: Flag,
    nnz: Index,
    rows: *mut Index,
    columns: *mut Index,
    values: *mut Number,
    user: User,
) -> Flag {
    unsafe {
        Context::callback(user, |c| {
            if values.is_null() {
                write_pattern(
                    &c.definition.hessian,
                    output(rows, nnz),
                    output(columns, nnz),
                );
                Ok(())
            } else {
                c.evaluator.hessian(
                    input(x, n),
                    objective_factor,
                    input(lambda, m),
                    output(values, nnz),
                )
            }
        })
    }
}

fn ptr(text: &CStr) -> *mut c_char {
    text.as_ptr().cast_mut()
}

pub(crate) fn solve(
    definition: &Definition,
    evaluator: &dyn Evaluate,
    start: &mut [f64],
    iterations: u32,
    tolerance: f64,
) -> Result<Outcome, String> {
    // The Ipopt C wrapper uses the process-global Fortran MUMPS driver.
    static IPOPT: Mutex<()> = Mutex::new(());
    let _guard = IPOPT.lock().map_err(|error| error.to_string())?;
    let size = |n| Index::try_from(n).map_err(|_| "NLP exceeds Ipopt index range".to_owned());
    let n = size(start.len())?;
    let m = size(definition.constraint_bounds.len())?;
    if n == 0 || definition.variable_bounds.len() != start.len() {
        return Err("invalid Ipopt variable count".into());
    }
    let nnz_j = size(definition.jacobian.len())?;
    let nnz_h = size(definition.hessian.len())?;
    let bounds = |rows: &[[f64; 2]]| -> (Vec<f64>, Vec<f64>) {
        rows.iter()
            .map(|&[lo, hi]| (lo.max(-1e19), hi.min(1e19)))
            .unzip()
    };
    let (mut lower, mut upper) = bounds(&definition.variable_bounds);
    let (mut g_lower, mut g_upper) = bounds(&definition.constraint_bounds);
    // The C interface accesses only the declared length of each array. Its callbacks
    // use zero-based sparse coordinates and the Hessian is supplied in lower-triangle form.
    let raw = unsafe {
        CreateIpoptProblem(
            n,
            lower.as_mut_ptr(),
            upper.as_mut_ptr(),
            m,
            g_lower.as_mut_ptr(),
            g_upper.as_mut_ptr(),
            nnz_j,
            nnz_h,
            0,
            Some(objective),
            Some(constraints),
            Some(gradient),
            Some(jacobian),
            Some(hessian),
        )
    };
    let problem = Handle(NonNull::new(raw).ok_or("Ipopt could not create the problem")?);
    let raw = problem.0.as_ptr();
    let options = unsafe {
        [
            // Never let a build pick another solver found on the machine.
            AddIpoptStrOption(raw, ptr(c"linear_solver"), ptr(c"mumps")),
            AddIpoptStrOption(raw, ptr(c"hessian_approximation"), ptr(c"exact")),
            AddIpoptStrOption(raw, ptr(c"nlp_scaling_method"), ptr(c"none")),
            AddIpoptStrOption(raw, ptr(c"honor_original_bounds"), ptr(c"yes")),
            AddIpoptStrOption(raw, ptr(c"sb"), ptr(c"yes")),
            AddIpoptNumOption(raw, ptr(c"tol"), tolerance),
            AddIpoptNumOption(raw, ptr(c"constr_viol_tol"), tolerance),
            AddIpoptNumOption(raw, ptr(c"bound_relax_factor"), 0.0),
            AddIpoptIntOption(raw, ptr(c"print_level"), 0),
            AddIpoptIntOption(
                raw,
                ptr(c"max_iter"),
                Index::try_from(iterations).map_err(|_| "invalid Ipopt iteration limit")?,
            ),
        ]
    };
    if options.contains(&0) {
        return Err("Ipopt did not accept benchmark solver options".into());
    }
    let mut context = Context {
        evaluator,
        definition,
        last_error: None,
    };
    let mut objective_value = f64::NAN;
    let status = unsafe {
        IpoptSolve(
            raw,
            start.as_mut_ptr(),
            std::ptr::null_mut(),
            &mut objective_value,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            (&mut context as *mut Context<'_>).cast(),
        )
    };
    Ok(Outcome {
        status,
        objective: objective_value,
        last_callback_error: context.last_error,
    })
}
