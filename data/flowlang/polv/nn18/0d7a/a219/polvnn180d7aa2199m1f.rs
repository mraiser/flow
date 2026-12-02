let nonhexchars = "ghijklmnopqrstuvwxyz";
// OS CSPRNG, rejection-sampled: 240 = 12 * 20 keeps every letter equally likely.
let mut b = [0u8; 1];
loop {
  secure_bytes(&mut b);
  if b[0] < 240 { break; }
}
let x = (b[0] % 20) as usize;
nonhexchars[x..x+1].to_string()