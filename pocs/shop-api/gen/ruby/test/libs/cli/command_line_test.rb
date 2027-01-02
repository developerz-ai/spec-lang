# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): tests of the command line, on the app it was
# built into.
# The same in every app that uses `cli`; change the library, not this file.

require "delegate"
require "minitest/autorun"
require "stringio"
require "tmpdir"
require "app"

module Libs
  module Cli
    class CommandLineTest < Minitest::Test
      # An app that another library runs has `cli` for its output alone.
      def setup
        skip "another library runs this app" unless App::LIBRARIES.first.equal?(Cli)
      end

      def run_app(*argv, env: {})
        out = StringIO.new
        err = StringIO.new
        code = Cli.run(PROGRAM, App::MANIFEST, argv, out:, err:, env:)
        [code, out.string, err.string]
      end

      def table = Table.new(PROGRAM, App::MANIFEST)

      def test_no_arguments_is_help_on_standard_error
        code, out, err = run_app
        assert_equal [USAGE, "", table.help], [code, out, err]
      end

      def test_help_lists_every_command_once
        code, out, err = run_app("--help")
        assert_equal [OK, ""], [code, err]
        table.commands.each { |command| assert_equal 1, out.scan(/^  #{Regexp.escape(command.name)}( |$)/).size }
      end

      def test_help_wins_before_the_end_of_flags_only
        assert Parser.help?(["x", "-h"])
        refute Parser.help?(["x", "--", "--help"])
      end

      def test_an_unknown_command_is_a_usage_error
        code, out, err = run_app("no-such-command")
        said = table.commands.any?(&:hides) ? "argument 1: unknown command" : "unknown command \"no-such-command\""
        assert_equal [USAGE, "", "error: #{said}\n"], [code, out, err]
      end

      def test_an_unknown_flag_is_a_usage_error
        table.commands.each do |command|
          code, out, err = run_app(command.name, "--no-such-flag")
          said = command.hides ? "argument 2: unknown flag" : "unknown flag --no-such-flag"
          assert_equal [USAGE, "", "error: #{said}\n"], [code, out, err]
        end
      end

      def test_a_missing_positional_is_named
        table.commands.reject { |command| command.positionals.empty? }.each do |command|
          code, _, err = run_app(command.name)
          assert_equal [USAGE, "error: missing #{command.positionals.first.shown}\n"], [code, err]
        end
      end

      # A rule that calls itself, and nothing ends that.
      class Endless < SimpleDelegator
        def call(args) = call(args).nil?
      end

      def test_a_call_without_an_end_is_told_on_one_line
        require "libs/cli/dispatch"
        command = table.commands.first or skip("no command")
        out = StringIO.new
        err = StringIO.new
        code = Dir.mktmpdir do |dir|
          env = { "#{App::MANIFEST.variables}_STORE" => File.join(dir, "store.json") }
          call = Invocation.new(command: command.with(rule: Endless.new(command.rule)), args: [])
          Dispatch.call(PROGRAM, App::MANIFEST, call, sentences: {}, env:, out:, err:)
        end
        assert_equal [REFUSED, ""], [code, out.string]
        assert_match(/\Aerror: E-RUNTIME: SystemStackError at \S+:\d+\n\z/, err.string)
      end

      def test_a_store_that_is_not_json_is_unreadable_and_left_alone
        skip "this app has no `@store`" unless App::MANIFEST.note("store")
        Dir.mktmpdir do |dir|
          path = File.join(dir, "store.json")
          File.write(path, "not json\n")
          table.commands.select { |command| command.positionals.empty? }.each do |command|
            code, out, err = run_app(command.name, env: { "#{App::MANIFEST.variables}_STORE" => path })
            assert_equal [STORE, "", "error: store #{path}: unreadable\n"], [code, out, err]
            assert_equal "not json\n", File.read(path)
          end
        end
      end
    end
  end
end
