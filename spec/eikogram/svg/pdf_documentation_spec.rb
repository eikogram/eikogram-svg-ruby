# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikogram::Svg::Pdf do
  %w[features/conversion reference/api understanding/transformers].each do |page|
    it "documents the direct PDF inputs in #{page}" do
      inputs = [Eikogram::Svg::Emf, Eikogram::Svg::Eps, Eikogram::Svg::Ps, Eikogram::Svg::Cgm]
      methods = inputs.map { |input| "#{input.name}#to_pdf" }
      expect(File.read("docs/#{page}.adoc")).to include(*methods)
    end
  end

  %w[features/format-detection reference/api].each do |page|
    it "lists the CGM detection result in #{page}" do
      format = Eikogram::Svg::FileMagic.detect("spec/examples/line.cgm")
      expect(format).to eq(:cgm)
      expect(File.read("docs/#{page}.adoc")).to include("`#{format.inspect}`")
    end
  end

  %w[eikogram-pdf eikogram-cgm eikogram-emf eikogram-postscript].each do |name|
    it "lists the gemspec requirement for #{name}" do
      dependencies = Gem::Specification.load("eikogram-svg.gemspec").runtime_dependencies
      dependency = dependencies.find { |dep| dep.name == name }
      table = File.read("docs/features/external-dependencies.adoc")
      row = table.split(/\r?\n\r?\n/).find { |entry| entry.start_with?("|`#{name}`") }
      expect(row).to include(dependency.requirement.to_s)
    end
  end
end
