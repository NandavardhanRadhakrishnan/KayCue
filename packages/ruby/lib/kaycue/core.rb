# frozen_string_literal: true

require "json"
require "wasmtime"

module KayCue
  # Sends messages to `kaycue.wasm`. Each object has its own WebAssembly instance, which holds one schema.
  class Core
    # A Ruby fiber has a stack of about 512 KiB, and running out of it would crash the process.
    # Valid queries need less than 64 KiB.
    ENGINE_OPTIONS = { max_wasm_stack: 256 * 1024 }.freeze
    LOAD_LOCK = Mutex.new

    # Compiles the WebAssembly file once and shares it between all instances.
    def self.wasm
      LOAD_LOCK.synchronize do
        @wasm ||= begin
          engine = Wasmtime::Engine.new(**ENGINE_OPTIONS)
          [engine, Wasmtime::Module.from_file(engine, File.join(__dir__, "kaycue.wasm"))]
        end
      end
    end

    def initialize(tables)
      @tables = tables
      @lock = Mutex.new
      call(method: "checkAccess", access: [])
    end

    # Sends a request, which must contain only plain values, and returns the response.
    def call(request)
      response = @lock.synchronize do
        instance = @instance || start
        # After a crash, or if the thread is stopped halfway, the state of the instance is unknown.
        # Therefore, it is kept only if the call finishes. Otherwise, the next call starts a new one.
        @instance = nil
        send_message(instance, request).tap { @instance = instance }
      end
      raise ConfigError, response["configError"] if response.key?("configError")

      response
    end

    private

    Instance = Struct.new(:memory, :reserve, :run, :response)
    private_constant :Instance

    def start
      engine, wasm = Core.wasm
      exports = Wasmtime::Instance.new(Wasmtime::Store.new(engine), wasm).exports
      functions = %w[kaycue_reserve kaycue_call kaycue_response].map { |name| exports.fetch(name).to_func }
      instance = Instance.new(exports.fetch("memory").to_memory, *functions)
      response = send_message(instance, { method: "setSchema", tables: @tables })
      raise ConfigError, response["configError"] if response.key?("configError")

      instance
    end

    def send_message(instance, request)
      json = JSON.generate(request)
      instance.memory.write(unsigned(instance.reserve.call(json.bytesize)), json)
      length = unsigned(instance.run.call)
      json = instance.memory.read(unsigned(instance.response.call), length)
      JSON.parse(json.force_encoding(Encoding::UTF_8))
    end

    # Wasmtime returns signed 32-bit integers.
    def unsigned(number) = number & 0xffff_ffff
  end
  private_constant :Core
end
