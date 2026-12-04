using Dates, SHA, JSON, GasModels, Ipopt
GasModels.logger_config!("error")

include("stationary_gaslib.jl")

# MatGas SI columns and the WP pipe equation follow the pinned upstream tag.
# https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/test/data/matgas/case-6-gf.m
function table(io, name, rows)
    isempty(rows) && return
    println(io, "mgc.", name, " = [")
    for row in rows
        all(isfinite, row) || error("nonfinite numeric value in " * name)
        println(io, join(row, " "))
    end
    println(io, "];")
end

function convert(io, input)
    net, bounds, gas, closure = (input[k] for k in ("network","boundary_conditions","gas","closure"))
    gas["eos"] == "ideal" || error("the adapter requires an explicitly isothermal ideal gas")
    closure["friction_law"] == "darcy_constant" || error("the adapter requires constant Darcy friction")
    nodes, edges = net["nodes"], net["edges"]
    all(x -> x["elevation_m"] == nodes[1]["elevation_m"], nodes) || error("this adapter requires a level network")
    all(x -> x["kind"] == "pipe", edges) || error("this adapter supports passive pipes")
    ids = Dict(n["id"] => i for (i,n) in enumerate(nodes))
    length(ids) == length(nodes) || error("duplicate node")
    pressure, nomination = bounds["pressure_pa_abs"], bounds["mass_injection_kg_s"]
    all(k -> haskey(ids,k), union(keys(pressure),keys(nomination))) || error("unknown boundary node")
    isempty(intersect(keys(pressure),keys(nomination))) || error("a node has both imposed pressure and injection")
    c = sqrt(gas["specific_gas_constant_j_kg_k"] * gas["temperature_k"])
    scale = input["gasmodels_scaling"]
    println(io,"function mgc = gazflow_case")
    println(io,"mgc.version = '2';\nmgc.economic_weighting = 1.0;")
    for (field,val) in (("gas_specific_gravity",gas["specific_gravity"]),("specific_heat_capacity_ratio",gas["cp_over_cv"]),
        ("temperature",gas["temperature_k"]),("compressibility_factor",1),("sound_speed",c),
        ("base_pressure",scale["pressure_pa"]),("base_length",scale["length_m"]),("base_flow",scale["mass_flow_kg_s"]))
        isfinite(val) && val > 0 || error("invalid " * field)
        println(io,"mgc.",field," = ",val,";")
    end
    println(io,"mgc.units = 'si';\nmgc.is_per_unit = 0;")
    junctions, pipes, receipts, deliveries = [], [], [], []
    for (i,node) in enumerate(nodes)
        id = node["id"]
        b = node["pressure_bounds_pa_abs"]
        fixed = haskey(pressure,id)
        nominal = fixed ? pressure[id] : (b["min"] + b["max"]) / 2
        0 < b["min"] <= nominal <= b["max"] || error("pressure outside bounds at " * id)
        push!(junctions,[i,b["min"],b["max"],nominal,Int(fixed),1])
        if fixed
            # The pressure anchor supplies a computed flow within its explicit source bounds.
            f=node["mass_flow_bounds_kg_s"]
            0 <= f["min"] < f["max"] || error("invalid source bounds at " * id)
            push!(receipts,[length(receipts)+1,i,f["min"],f["max"],(f["min"]+f["max"])/2,1,1,0])
        else
            q=get(nomination,id,0.0)
            if q>0
                push!(receipts,[length(receipts)+1,i,q,q,q,0,1,0])
            elseif q<0
                push!(deliveries,[length(deliveries)+1,i,-q,-q,-q,0,1,0])
            end
        end
    end
    for (i,e) in enumerate(edges)
        from,to = ids[e["from"]],ids[e["to"]]
        b1,b2 = nodes[from]["pressure_bounds_pa_abs"],nodes[to]["pressure_bounds_pa_abs"]
        push!(pipes,[i,from,to,e["diameter_m"],e["length_m"],closure["darcy_factor"],
                     min(b1["min"],b2["min"]),max(b1["max"],b2["max"]),1,1])
    end
    table(io,"junction",junctions); table(io,"pipe",pipes)
    table(io,"receipt",receipts); table(io,"delivery",deliveries)
end

function solve_case(case)
    input=case["input"]
    haskey(input, "gaslib") && return solve_stationary_gaslib(input)
    mktempdir() do directory
        filename=joinpath(directory,"case.m")
        open(io->convert(io,input), filename,"w")
        result=GasModels.solve_gf(filename,GasModels.WPGasModel,Ipopt.Optimizer)
        string(result["termination_status"]) in ("LOCALLY_SOLVED","OPTIMAL") ||
            error("unresolved WP solve: " * string(result["termination_status"]))
        string(result["primal_status"])=="FEASIBLE_POINT" || error("no feasible primal solution")
        solution=result["solution"]
        GasModels.make_si_units!(solution)
        nodes=Dict(n["id"]=>Dict("pressure_pa_abs"=>solution["junction"][string(i)]["p"]) for (i,n) in enumerate(input["network"]["nodes"]))
        edges=Dict(e["id"]=>Dict("mass_flow_kg_s"=>solution["pipe"][string(i)]["f"]) for (i,e) in enumerate(input["network"]["edges"]))
        return Dict("nodes"=>nodes,"edges"=>edges)
    end
end

function main(args)
    length(args)==3 && args[2]=="--generated-on" || error("usage: run.jl CASE --generated-on YYYY-MM-DD")
    raw = read(args[1]); case = JSON.parse(String(copy(raw))); day=string(Date(args[3]))
    case["schema"]=="validation-case/v1" && case["kind"]=="feasibility" || error("expected a neutral feasibility case")
    results=redirect_stdout(stderr) do
        solve_case(case)
    end
    id=case["id"]
    provenance=Dict("tool"=>"GasModels.jl WPGasModel / Ipopt","version"=>"$(pkgversion(GasModels)) / $(pkgversion(Ipopt))",
        "generated_on"=>day,"command"=>"back/oracles/run.sh gasmodels $id --generated-on $day","input_sha256"=>bytes2hex(sha256(raw)))
    println(JSON.json(Dict("schema"=>"validation-output/v1","case_id"=>id,"provenance"=>provenance,"results"=>results),2))
end

if abspath(PROGRAM_FILE) == @__FILE__
    main(ARGS)
end
