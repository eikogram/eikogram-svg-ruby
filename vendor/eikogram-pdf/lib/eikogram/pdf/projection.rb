# frozen_string_literal: true

module Eikogram
  module Pdf
    # Adapters that draw a source model onto a PDF page.
    module Projection
      autoload :Base, File.expand_path("projection/base", __dir__)
      autoload :Cgm, File.expand_path("projection/cgm", __dir__)
      autoload :Emf, File.expand_path("../../pdfrb/projection/emf", __dir__)
      autoload :PostScript, File.expand_path("projection/post_script", __dir__)

      # Load a source gem only when its adapter needs it. Leave errors
      # from dependencies inside an installed gem intact.
      def self.require_optional(gem_name)
        require gem_name
      rescue LoadError => e
        raise unless e.path == gem_name

        line = %(gem "#{gem_name}", require: false)
        raise e, "Eikogram::Pdf::Projection requires the optional #{gem_name} gem. Add #{line} to your Gemfile."
      end
    end
  end
end
