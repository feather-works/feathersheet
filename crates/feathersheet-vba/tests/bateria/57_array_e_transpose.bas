' Array numa linha, Application.Transpose numa coluna, Cells(1, "G"), Rows/Columns.Count e Choose.
'@espera A1 = 1
'@espera C1 = 3
'@espera E1 = 4
'@espera E3 = 6
'@espera G1 = g
'@espera H1 = 3x3
'@espera H2 = b
'@espera H3 = 9
Sub Teste()
    Range("A1:C1").Value = Array(1, 2, 3)
    Range("E1:E3").Value = Application.Transpose(Array(4, 5, 6))
    Cells(1, "G").Value = "g"
    Range("H1").Value = Range("A1:C3").Rows.Count & "x" & Range("A1:C3").Columns.Count
    Range("H2").Value = Choose(2, "a", "b", "c")
    Range("H3").Value = Range("A1:C3").Cells.Count
End Sub
