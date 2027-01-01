# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikogram::Svg::SvgLinkFilter do
  let(:ns) { 'xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"' }

  def filtered(body)
    described_class.call(%(<svg #{ns} viewBox="0 0 10 10">#{body}</svg>))
  end

  it "returns content without anchors unchanged" do
    content = %(<svg #{ns} viewBox="0 0 10 10"><image href="data:image/png;base64,AAAA"/></svg>)

    expect(described_class.call(content)).to be(content)
  end

  it "removes relative and scheme hrefs from anchors and keeps the linked shapes" do
    result = filtered('<a href="1"><polygon points="0,0 1,1 2,2"/></a>' \
                      '<a href="mn://action_schema"><rect width="2" height="2"/></a>')

    expect(result).not_to include("href=")
    expect(result).to include("<polygon")
    expect(result).to include("<rect")
  end

  it "removes non-fragment xlink:href from anchors" do
    result = filtered('<a xlink:href="https://example.test/x"><rect width="1" height="1"/></a>')

    expect(result).not_to include("xlink:href=")
  end

  it "keeps same-document fragment anchors" do
    result = filtered('<a href="#target"><rect width="1" height="1"/></a>')

    expect(result).to include('href="#target"')
  end

  it "keeps resource references on non-anchor elements for the renderer policy" do
    result = filtered('<image href="https://example.test/a.png" width="1" height="1"/>' \
                      '<use href="#shape"/>')

    expect(result).to include('href="https://example.test/a.png"')
    expect(result).to include('href="#shape"')
  end

  it "handles namespace-prefixed anchors" do
    result = described_class.call(
      %(<svg xmlns="http://www.w3.org/2000/svg" xmlns:s="http://www.w3.org/2000/svg" viewBox="0 0 1 1">) +
        %(<s:a href="1"><rect width="1" height="1"/></s:a></svg>),
    )

    expect(result).not_to include('href="1"')
  end

  it "returns malformed content unchanged for the renderer to report" do
    content = '<svg xmlns="http://www.w3.org/2000/svg"><a href="1"><rect/></svg>'

    expect(described_class.call(content)).to eq(content)
  end
end
