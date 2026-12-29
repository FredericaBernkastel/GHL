module adder(
  input  clk, a, b,
  output s, co);
  logic [8:0] x, y;
  assign x[0] = a;
  assign y[0] = b;
  for (genvar k=0;
       k<8; k++) begin
    assign x[k+1] =
      x[k] ^ y[k];
    always @(posedge clk)
      y[k+1] <=
        x[k] & y[k];
  end
  assign s  = x[8];
  assign co = y[8];
endmodule
