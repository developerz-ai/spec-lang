# frozen_string_literal: true

# The Ruby runtime of the `peer` library (libs/peer/real/ruby): a program that answers lines until its input ends.
# The same in every app that uses `peer`; change the library, not this file.

require "stringio"
require_relative "cli"

module Libs
  # A line is a command of the app and its arguments, with a tab between them. Each line the rule sent comes back after
  # `> `, then `ok`, or `no <why>` when it was refused; the store holds the new world before the first of them. The
  # process's one argument, when there is one, is where the store is.
  module Peer
    def self.run(program, app, argv, stdin:, out:, env:, **)
      env = env.to_h.merge("#{app.note("bin")["name"].upcase}_STORE" => argv.fetch(0)) unless argv.empty?
      stdin.each_line(chomp: true) do |line|
        out.write(answer(program, app, line.split("\t", -1), env))
        out.flush
      end
      Cli::OK
    end

    def self.answer(program, app, words, env)
      said = StringIO.new
      refused = StringIO.new
      code = Cli.run(program, app, words, out: said, err: refused, env:)
      return "no #{refused.string.lines.first.to_s.chomp.delete_prefix("error: ")}\n" unless code == Cli::OK

      "#{said.string.lines.map { |line| "> #{line}" }.join}ok\n"
    end
  end
end
