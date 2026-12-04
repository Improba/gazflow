# Replay the published full nomination at all boundaries of the two L5c WP cases.
# The pressure at each junction remains bounded by its technical and scenario interval.
using JSON
include("run.jl")

function nominated_case(path)
    case = JSON.parsefile(path)
    input = case["input"]
    boundary = input["boundary_conditions"]
    fixed = input["gaslib"]["nominated_injection_at_pressure_nodes_kg_s"]
    Set(keys(boundary["pressure_pa_abs"])) == Set(keys(fixed)) || error("incomplete nomination")
    empty!(boundary["pressure_pa_abs"])
    merge!(boundary["mass_injection_kg_s"], fixed)
    solution = redirect_stdout(stderr) do
        solve_stationary_gaslib(input)
    end
    achieved = Dict(node["id"] => 0.0 for node in input["network"]["nodes"])
    flow_violation = 0.0
    pressure_violation = 0.0
    for node in input["network"]["nodes"]
        p = solution["nodes"][node["id"]]["pressure_pa_abs"]
        limits = node["pressure_bounds_pa_abs"]
        pressure_violation = max(pressure_violation, limits["min"] - p, p - limits["max"])
    end
    for edge in input["network"]["edges"]
        rate = solution["edges"][edge["id"]]["mass_flow_kg_s"]
        limits = edge["flow_bounds_kg_s"]
        flow_violation = max(flow_violation, limits["min"]-rate, rate-limits["max"])
        if edge["kind"] == "pipe"
            for id in (edge["from"],edge["to"])
                pressure_violation = max(pressure_violation, solution["nodes"][id]["pressure_pa_abs"]-edge["pressure_max_pa_abs"])
            end
        end
        achieved[edge["from"]] += rate
        achieved[edge["to"]] -= rate
    end
    requested = boundary["mass_injection_kg_s"]
    worst = maximum(abs(q-get(requested, id, 0.0)) for (id,q) in achieved)
    for node in input["network"]["nodes"]
        if haskey(node, "mass_flow_bounds_kg_s")
            q, limits = achieved[node["id"]], node["mass_flow_bounds_kg_s"]
            flow_violation = max(flow_violation, limits["min"]-q, q-limits["max"])
        end
    end
    Dict("maximum_mass_error_kg_s"=>worst,"maximum_flow_bound_violation_kg_s"=>flow_violation,
         "maximum_pressure_bound_violation_pa"=>pressure_violation,
         "verified_nomination"=>max(worst,flow_violation) <= 1e-6 && pressure_violation <= 1.,
         "bypassed_stations"=>[e["id"] for e in input["network"]["edges"] if get(e,"mode","")=="bypass"],
         "gas"=>input["gas"],"source_sha256"=>input["gaslib"]["source_sha256"])
end

for path in ARGS
    result = try
        nominated_case(path)
    catch e
        Dict("solver_error"=>sprint(showerror,e),"verified_nomination"=>false)
    end
    println(JSON.json(Dict("case"=>JSON.parsefile(path)["id"],"result"=>result)))
end
