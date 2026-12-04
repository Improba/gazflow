# GasLib-40/135 adapted to the pinned WPGasModel with explicit boundaries.
# MatGas format and dispatch flags: GasModels.jl v0.13.4 src/io/matgas.jl.
function convert_stationary_gaslib(io, input)
    net, bounds, gas, closure = (input[k] for k in ("network", "boundary_conditions", "gas", "closure"))
    gas["eos"] == "ideal" || error("this case requires an isothermal ideal gas")
    closure["friction_law"] == "nikuradse" && !closure["convective_momentum"] ||
        error("WPGasModel requires the nonconvective Nikuradse closure")
    nodes, edges = net["nodes"], net["edges"]
    all(x -> x["elevation_m"] == first(nodes)["elevation_m"], nodes) ||
        error("WPGasModel does not preserve elevation differences")
    ids = Dict(n["id"] => i for (i,n) in enumerate(nodes))
    length(ids) == length(nodes) || error("duplicate node")
    pressure, nomination = bounds["pressure_pa_abs"], bounds["mass_injection_kg_s"]
    all(k -> haskey(ids,k), union(keys(pressure),keys(nomination))) ||
        error("unknown boundary node")
    isempty(intersect(keys(pressure),keys(nomination))) ||
        error("a node has both imposed pressure and injection")
    lower = [n["pressure_bounds_pa_abs"]["min"] for n in nodes]
    upper = [n["pressure_bounds_pa_abs"]["max"] for n in nodes]
    for e in edges
        from, to = ids[e["from"]], ids[e["to"]]
        if e["kind"] == "pipe"
            for j in (from, to)
                upper[j] = min(upper[j], e["pressure_max_pa_abs"])
            end
        elseif e["kind"] == "compressor_station" && e["mode"] == "compression"
            lower[from] = max(lower[from], e["inlet_min_pa_abs"])
            upper[to] = min(upper[to], e["outlet_max_pa_abs"])
        end
    end
    c = sqrt(gas["specific_gas_constant_j_kg_k"] * gas["temperature_k"])
    scale = input["gasmodels_scaling"]
    println(io, "function mgc = gazflow_case\nmgc.version = '2';\nmgc.economic_weighting = 1.0;")
    # Use the same mass-based gas constant in the MatGas metadata and the WP sound speed.
    # R and normalized molar mass are taken directly from the pinned GasModels SI convention.
    gas_constant = 8.314
    molar_mass = gas_constant / gas["specific_gas_constant_j_kg_k"]
    for (field,val) in (("gas_specific_gravity", molar_mass / 0.0289626),
        ("gas_molar_mass", molar_mass), ("R", gas_constant),
        ("specific_heat_capacity_ratio", gas["cp_over_cv"]), ("temperature", gas["temperature_k"]),
        ("compressibility_factor", 1), ("sound_speed", c),
        ("base_pressure", scale["pressure_pa"]), ("base_length", scale["length_m"]),
        ("base_flow", scale["mass_flow_kg_s"]))
        isfinite(val) && val > 0 || error("invalid " * field)
        println(io, "mgc.", field, " = ", val, ";")
    end
    println(io, "mgc.units = 'si';\nmgc.is_per_unit = 0;")
    junctions, pipes, stations, bypasses, receipts, deliveries, transfers = [], [], [], [], [], [], []
    for (i,node) in enumerate(nodes)
        id = node["id"]
        fixed = haskey(pressure,id)
        nominal = fixed ? pressure[id] : (lower[i] + upper[i])/2
        0 < lower[i] <= nominal <= upper[i] || error("pressure outside bounds at " * id)
        # For a fixed pressure set both bounds, in addition to the junction type.
        push!(junctions, [i, fixed ? nominal : lower[i], fixed ? nominal : upper[i], nominal, Int(fixed), 1])
        if fixed
            f = node["mass_flow_bounds_kg_s"]
            f["min"] < f["max"] || error("invalid pressure-boundary source rates at " * id)
            nominal_flow = (f["min"] + f["max"])/2
            if f["min"] < 0
                # A MatGas transfer uses withdrawal sign, opposite to the neutral case.
                push!(transfers,[length(transfers)+1,i,-f["max"],-f["min"],-nominal_flow,1,1,0,0])
            else
                push!(receipts,[length(receipts)+1,i,f["min"],f["max"],nominal_flow,1,1,0])
            end
        else
            q = get(nomination, id, 0.0)
            if q > 0
                push!(receipts,[length(receipts)+1,i,q,q,q,0,1,0])
            elseif q < 0
                push!(deliveries,[length(deliveries)+1,i,-q,-q,-q,0,1,0])
            end
        end
    end
    families = Dict{String,String}()
    for (k,e) in enumerate(edges)
        from, to = ids[e["from"]], ids[e["to"]]
        id = e["id"]
        haskey(families, id) && error("duplicate edge " * id)
        f = e["flow_bounds_kg_s"]
        if e["kind"] == "pipe"
            diameter = e["diameter_m"]
            friction = 1 / (-2 * log10(e["roughness_m"] / (3.7 * diameter)))^2
            push!(pipes,[k,from,to,diameter,e["length_m"],friction,
                min(lower[from],lower[to]),min(e["pressure_max_pa_abs"],max(upper[from],upper[to])),1,Int(f["min"]<0)])
            families[id] = "pipe"
        elseif e["kind"] == "compressor_station" && e["mode"] == "bypass"
            e["declares_bypass"] || error("undeclared bypass " * id)
            push!(bypasses, [k,from,to,1,Int(f["min"]<0)])
            families[id] = "short_pipe"
        elseif e["kind"] == "compressor_station" && e["mode"] == "compression"
            rmin = get(e, "pressure_ratio", 1.0)
            rmax = get(e, "pressure_ratio", upper[to]/lower[from])
            1 <= rmin <= rmax || error("invalid compression ratio at " * id)
            # 1e100 is the no-energy-bound sentinel used by the upstream GasLib-40 MatGas fixture.
            # The simplified station has no individual compressors, drive or fuel model.
            push!(stations,[k,from,to,rmin,rmax,1e100,max(0,f["min"]),f["max"],
                lower[from],upper[from],lower[to],upper[to],1,0,1])
            families[id] = "compressor"
        else
            error("unsupported connection " * id)
        end
    end
    table(io,"junction",junctions); table(io,"pipe",pipes); table(io,"compressor",stations)
    table(io,"short_pipe",bypasses); table(io,"receipt",receipts); table(io,"delivery",deliveries)
    table(io,"transfer",transfers)
    return families
end

function solve_stationary_gaslib(input)
    mktempdir() do directory
        filename = joinpath(directory, "case.m")
        kinds = open(io -> convert_stationary_gaslib(io, input), filename, "w")
        data = GasModels.parse_file(filename)
        # parse_file computes generic bounds for pipes, then normalizes flows. Intersect
        # those bounds with the original GasLib limits before building the WP model.
        flow_scale = data["per_unit"] ? data["base_flow"] : 1.0
        for (k,e) in enumerate(input["network"]["edges"])
            component = data[kinds[e["id"]]][string(k)]
            bound = e["flow_bounds_kg_s"]
            component["flow_min"] = max(component["flow_min"], bound["min"]/flow_scale)
            component["flow_max"] = min(component["flow_max"], bound["max"]/flow_scale)
            component["flow_min"] <= component["flow_max"] || error("empty flow bounds on " * e["id"])
        end
        result = GasModels.solve_gf(data, GasModels.WPGasModel, Ipopt.Optimizer)
        string(result["termination_status"]) in ("LOCALLY_SOLVED", "OPTIMAL") ||
            error("unresolved WP solve: " * string(result["termination_status"]))
        string(result["primal_status"]) == "FEASIBLE_POINT" || error("no feasible WP primal solution")
        solution = result["solution"]
        pressure_scale = data["per_unit"] ? data["base_pressure"] : 1.0
        # The generic SI solution converter leaves short-pipe output key f in per-unit.
        # Apply the declared base to each reported field, including the bypass family.
        nodes = Dict(n["id"] => Dict("pressure_pa_abs" => pressure_scale * solution["junction"][string(i)]["p"])
                     for (i,n) in enumerate(input["network"]["nodes"]))
        edges = Dict(e["id"] => Dict("mass_flow_kg_s" => flow_scale * solution[kinds[e["id"]]][string(k)]["f"])
                      for (k,e) in enumerate(input["network"]["edges"]))
        return Dict("nodes" => nodes, "edges" => edges)
    end
end
