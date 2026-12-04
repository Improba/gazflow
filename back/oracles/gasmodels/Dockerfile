FROM julia:1.10.10-bookworm@sha256:2323a3445e7701cf8f7190293e360e4f67c7e43de24480183f178aa1062dc99b
ENV JULIA_PROJECT=/oracle JULIA_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 JULIA_PKG_PRECOMPILE_AUTO=0
WORKDIR /oracle
COPY gasmodels/Project.toml gasmodels/Manifest.toml ./
RUN julia --startup-file=no -e 'using Pkg; Pkg.instantiate()'
COPY gasmodels/run.jl gasmodels/stationary_gaslib.jl ./
ENTRYPOINT ["julia", "--startup-file=no", "--project=/oracle", "/oracle/run.jl"]
